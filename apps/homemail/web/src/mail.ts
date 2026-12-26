import PostalMime, { Email } from "postal-mime";

export type Summary = {
  uid: number;
  flags: number;
  from: string;
  to: string;
  subject: string;
  date: string;
  id: string;
  parent: string;
  removed?: boolean;
};
export type Account = { owner: string; folders: string[]; people: string[] };
export type Draft = {
  to: string;
  subject: string;
  text: string;
  previous: number;
  parent: string;
  ref: string;
  files?: File[];
};
export type Page = {
  until: number;
  validity: number;
  next: number | null;
  items: Summary[];
};
export type FolderCache = { since: number; validity: number; items: Summary[] };
export const emptyDraft = (): Draft => ({
  to: "",
  subject: "",
  text: "",
  previous: 0,
  parent: "",
  ref: "",
});
export class HttpError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}
export let activeOwner = "";
export function setOwner(owner: string) {
  activeOwner = owner;
}
export async function api<T>(
  path: string,
  params: Record<string, string | number | boolean> = {},
  body?: BodyInit,
): Promise<T> {
  const url = new URL("/mail-api/" + path, location.origin);
  for (const [k, v] of Object.entries(params))
    url.searchParams.set(k, String(v));
  const r = await fetch(url, {
    method: body === undefined ? "GET" : "POST",
    body,
    headers: activeOwner ? { "X-Homemail-Account": activeOwner } : {},
    cache: "no-store",
  });
  if (!r.ok) throw new HttpError(r.status, await r.text());
  return (path === "raw" ? await r.arrayBuffer() : await r.json()) as T;
}
let database: Promise<IDBDatabase> | undefined;
function open(): Promise<IDBDatabase> {
  return (database ??= new Promise((resolve, reject) => {
    const r = indexedDB.open("homemail", 1);
    r.onupgradeneeded = () => r.result.createObjectStore("mail");
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  }));
}
export async function cached<T>(key: string[]): Promise<T | undefined> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const q = db.transaction("mail").objectStore("mail").get(key);
    q.onsuccess = () => resolve(q.result);
    q.onerror = () => reject(q.error);
  });
}
export async function save(key: string[], data: unknown) {
  const db = await open();
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction("mail", "readwrite");
    if (data === undefined) tx.objectStore("mail").delete(key);
    else tx.objectStore("mail").put(data, key);
    tx.oncomplete = () => resolve();
    tx.onabort = () => reject(tx.error);
  });
}
export async function clearPrivate() {
  const db = await open();
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction("mail", "readwrite");
    tx.objectStore("mail").clear();
    tx.oncomplete = () => resolve();
    tx.onabort = () => reject(tx.error);
  });
}
export async function sync(
  owner: string,
  folder: string,
  old: FolderCache,
): Promise<FolderCache> {
  const items = new Map(old.items.map((s) => [s.uid, s]));
  let after = 0,
    until: number | undefined;
  while (true) {
    const page: Page = await api<Page>("sync", {
      folder,
      since: old.since,
      validity: old.validity,
      after,
      ...(until === undefined ? {} : { until }),
    });
    if (old.validity && old.validity !== page.validity)
      return sync(owner, folder, { since: 0, validity: 0, items: [] });
    for (const row of page.items) {
      if (row.removed) items.delete(row.uid);
      else items.set(row.uid, row);
    }
    until = page.until;
    if (page.next === null)
      return {
        since: until,
        validity: page.validity,
        items: Array.from(items.values()).sort((a, b) => b.uid - a.uid),
      };
    after = page.next;
  }
}
export async function read(
  owner: string,
  folder: string,
  validity: number,
  uid: number,
): Promise<Email> {
  const key = [owner, "raw", folder, String(validity), String(uid)];
  let raw = await cached<ArrayBuffer>(key);
  if (!raw) {
    raw = await api<ArrayBuffer>("raw", { folder, validity, uid });
    await save(key, raw);
  }
  return PostalMime.parse(raw);
}
function base64(bytes: Uint8Array) {
  let binary = "";
  for (const b of bytes) binary += String.fromCharCode(b);
  return btoa(binary);
}
function encoded(text: string) {
  return base64(new TextEncoder().encode(text));
}
function wrap(data: string) {
  return data.match(/.{1,76}/g)?.join("\r\n") ?? "";
}
function clean(s: string) {
  if (/[\r\n\0]/.test(s)) throw new Error("Invalid header");
  return s;
}
export function addresses(to: string): string[] {
  return to
    .split(/[,;]/)
    .map((v) => v.trim())
    .filter(Boolean)
    .map((v) => {
      if (!/^[a-zA-Z0-9._-]+(?:@[a-zA-Z0-9._-]+)?$/.test(v))
        throw new Error("Use household names separated by commas");
      return v.includes("@") ? v : v + "@home.local";
    });
}
export async function compose(owner: string, d: Draft) {
  const id = crypto.randomUUID();
  const recipients = addresses(d.to);
  const subject = Array.from(clean(d.subject))
    .reduce<string[]>((words, c) => {
      if (!words.length || encoded(words[words.length - 1] + c).length > 56)
        words.push(c);
      else words[words.length - 1] += c;
      return words;
    }, [])
    .map((s) => "=?UTF-8?B?" + encoded(s) + "?=")
    .join("\r\n ");
  const headers = [
    "From: " + owner,
    "To: " + recipients.join(", "),
    "Subject: " + subject,
    "Date: " + new Date().toUTCString(),
    "Message-ID: <" + id + "@home.local>",
    "MIME-Version: 1.0",
  ];
  if (d.parent) {
    headers.push(
      "In-Reply-To: " + clean(d.parent),
      "References: " + clean(d.ref || d.parent),
    );
  }
  const plain =
    "Content-Type: text/plain; charset=UTF-8\r\nContent-Transfer-Encoding: base64\r\n\r\n" +
    wrap(encoded(d.text));
  if (d.files?.length) {
    const boundary = "home-" + id;
    headers.push(
      'Content-Type: multipart/mixed; boundary="' + boundary + '"',
      "",
      "--" + boundary,
      plain,
    );
    for (const f of d.files) {
      if (f.size > 24576)
        throw new Error("Attachments must be 24 KiB or smaller");
      const name = encodeURIComponent(clean(f.name)).replaceAll("'", "%27");
      headers.push(
        "--" + boundary,
        "Content-Type: " +
          (/^[\w.+-]+\/[\w.+-]+$/.test(f.type)
            ? f.type
            : "application/octet-stream"),
        "Content-Disposition: attachment; filename*=UTF-8''" + name,
        "Content-Transfer-Encoding: base64",
        "",
        wrap(base64(new Uint8Array(await f.arrayBuffer()))),
      );
    }
    headers.push("--" + boundary + "--");
  } else headers.push(plain);
  const raw = headers.join("\r\n") + "\r\n";
  if (new TextEncoder().encode(raw).length > 65536)
    throw new Error("Message exceeds 64 KiB");
  return { raw, to: recipients.join(",") };
}
