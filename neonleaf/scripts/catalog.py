"""Public catalog clients. Only extracted text and constrained formats reach the UI."""

import base64
import csv
import http.client
import ipaddress
import random
import socket
import ssl
import time
from pathlib import Path
from urllib.parse import urljoin, urlsplit
from xml.etree import ElementTree as ET
from readability import Document
from lxml import html

CACHE = Path(__file__).resolve().parents[1] / ".local"
PG = "https://www.gutenberg.org/cache/epub/"
SE = "https://standardebooks.org/"


def fetch(url, limit=8_000_000):
    for _ in range(5):
        u = urlsplit(url)
        if (
            u.scheme != "https"
            or not u.hostname
            or u.username
            or u.password
            or u.port not in (None, 443)
        ):
            raise ValueError("Use a public HTTPS link")
        addresses = socket.getaddrinfo(u.hostname, 443, type=socket.SOCK_STREAM)
        if not addresses or any(
            not ipaddress.ip_address(a[4][0]).is_global for a in addresses
        ):
            raise ValueError("Only public internet addresses are supported")
        ctx = ssl.create_default_context()
        con = http.client.HTTPSConnection(u.hostname, timeout=20, context=ctx)
        # Connect to the checked address without a second DNS lookup.
        with socket.create_connection((addresses[0][4][0], 443), timeout=20) as sock:
            con.sock = ctx.wrap_socket(sock, server_hostname=u.hostname)
            try:
                con.request(
                    "GET",
                    (u.path or "/") + ("?" + u.query if u.query else ""),
                    headers={
                        "User-Agent": "Neonleaf/1.0 Personal book importer",
                        "Accept-Encoding": "identity",
                    },
                )
                res = con.getresponse()
                if res.status in (301, 302, 303, 307, 308):
                    url = urljoin(url, res.getheader("Location", ""))
                    continue
                if res.status != 200:
                    raise ValueError(
                        f"Publisher returned HTTP {res.status}. Try a file import."
                    )
                raw = res.read(limit + 1)
                if len(raw) > limit:
                    raise ValueError("Source exceeded the download limit")
                return raw
            finally:
                con.close()
    raise ValueError("Too many redirects")


def cached(name, url, seconds, limit):
    p = CACHE / name
    if not p.exists() or time.time() - p.stat().st_mtime > seconds:
        try:
            data = fetch(url, limit)
            if name.endswith(".csv") and not data.startswith(b"Text#,"):
                raise ValueError("Invalid catalog")
            if name.endswith(".atom"):
                ET.fromstring(data)
            tmp = p.with_suffix(".part")
            tmp.write_bytes(data)
            tmp.replace(p)
        except Exception:
            if not p.exists():
                raise
    return p


def standard():
    p = cached("standard.atom", SE + "feeds/atom/new-releases", 86400, 4_000_000)
    for item in ET.parse(p).findall("{*}entry"):
        key = item.findtext("{*}id")
        href = next(
            (
                a.get("href")
                for a in item.findall("{*}link")
                if a.get("type") == "application/epub+zip"
            ),
            "",
        )
        if not key.startswith(SE + "ebooks/") or not href.startswith(
            key + "/downloads/"
        ):
            continue
        yield dict(
            key=key,
            href=href,
            title=item.findtext("{*}title"),
            author=item.findtext("{*}author/{*}name", ""),
            issued=item.findtext("{*}published", "")[:10],
            language="en",
            summary=item.findtext("{*}summary", ""),
            link=key,
        )


def gutenberg():
    p = cached("gutenberg.csv", PG + "feeds/pg_catalog.csv", 7 * 86400, 65_000_000)
    with p.open(encoding="utf-8-sig", newline="") as f:
        for row in csv.reader(f):
            if len(row) != 9 or row[1] != "Text" or not row[0].isdigit():
                continue
            key, _, issued, title, language, author, subjects, _, shelves = row
            yield dict(
                key=key,
                title=title,
                author=author,
                issued=issued,
                language=language,
                summary=subjects or shelves,
                link="https://www.gutenberg.org/ebooks/" + key,
            )


def catalog(b):
    terms = b.get("query", "").lower().split()
    lang = b.get("language", "en")
    results = []
    start = max(0, int(b.get("start", 0)))
    surprise = b.get("random", False)
    rows = standard if b.get("standard") else gutenberg
    for r in rows():
        if lang and lang not in r["language"].split(","):
            continue
        if terms:
            corpus = " ".join((r["key"], r["title"], r["author"], r["summary"])).lower()
            if not all(t in corpus for t in terms):
                continue
        results.append(r)
        if not surprise and len(results) > start + 12:
            break
    if surprise:
        return {"items": random.sample(results, min(1, len(results))), "more": False}
    return {"items": results[start : start + 12], "more": len(results) > start + 12}


def details(key):
    if not (key.isascii() and key.isdigit() and 0 < int(key) < 1000000):
        raise ValueError("Unknown Gutenberg ID")
    root = ET.fromstring(fetch(f"{PG}{key}/pg{key}.rdf", 2_000_000))
    description = root.findtext(".//{*}marc520", "")
    links = []
    for agent in root.findall(".//{*}creator/{*}agent"):
        for el in agent.findall("{*}webpage"):
            url = el.get("{http://www.w3.org/1999/02/22-rdf-syntax-ns#}resource", "")
            if url.startswith("https://en.wikipedia.org/wiki/"):
                links.append([agent.findtext("{*}name", "Author"), url])
                break
    return {"description": description, "authors": links}


def download(key):
    if key.isascii() and key.isdigit() and 0 < int(key) < 1000000:
        base = f"{PG}{key}/pg{key}"
        text = fetch(base + ".txt", 12_000_000).decode("utf-8-sig")
        try:
            cover = base64.b64encode(
                fetch(base + ".cover.medium.jpg", 2_000_000)
            ).decode("ascii")
        except Exception:
            cover = ""
        return {"text": text, "cover": cover}
    for entry in standard():
        if entry["key"] == key:
            href = entry["href"]
            raw = fetch(href, 40_000_000)
            if not raw.startswith(b"PK"):
                # Standard Ebooks sometimes sends a same-file HTML refresh.
                refresh = html.fromstring(raw).xpath(
                    '//meta[@http-equiv="refresh"]/@content'
                )
                if refresh:
                    link = urljoin(href, refresh[0].partition("url=")[2].strip())
                    if (
                        link.startswith(SE + "ebooks/")
                        and urlsplit(link).path == urlsplit(href).path
                    ):
                        raw = fetch(link, 40_000_000)
            if not raw.startswith(b"PK"):
                raise ValueError(
                    "Use the publisher page to download this EPUB and import the file."
                )
            return {"epub": base64.b64encode(raw).decode("ascii")}
    raise ValueError("This book has left the new releases feed")


def article(url):
    from charset_normalizer import from_bytes

    decoded = from_bytes(fetch(url, 4_000_000)).best()
    if decoded is None:
        raise ValueError("Unknown article encoding")
    doc = Document(str(decoded))
    tree = html.fromstring(doc.summary())
    text = "\n\n".join(
        " ".join(node.text_content().split())
        for node in tree.xpath("//h1|//h2|//h3|//p|//li[not(p)]|//pre")
    )
    if not text.strip():
        raise ValueError("No readable article. Try a text file instead.")
    return {"title": doc.short_title(), "text": text}
