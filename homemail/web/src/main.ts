import {
  Component,
  ChangeDetectionStrategy,
  ChangeDetectorRef,
  inject,
  OnInit,
  OnDestroy,
} from "@angular/core";
import { bootstrapApplication } from "@angular/platform-browser";
import type { Email } from "postal-mime";
import {
  Account,
  HttpError,
  setOwner,
  Draft,
  FolderCache,
  Summary,
  api,
  cached,
  clearPrivate,
  compose,
  emptyDraft,
  read,
  save,
  sync,
} from "./mail";

type Pending = {
  raw: string;
  token: string;
  to: string;
  previous: number;
  route: "send" | "draft";
};
@Component({
  selector: "home-mail",
  standalone: true,
  templateUrl: "./mail.html",
  changeDetection: ChangeDetectionStrategy.OnPush,
})
class HomeMail implements OnInit, OnDestroy {
  private change = inject(ChangeDetectorRef);
  owner = "";
  people: string[] = [];
  folders: string[] = [];
  folder = "INBOX";
  box: FolderCache = { since: 0, validity: 0, items: [] };
  name = "";
  password = "";
  query = "";
  filterBody = new Map<number, string>();
  busy = false;
  ready = false;
  error = "";
  notice = "";
  view: "list" | "message" | "compose" = "list";
  selected?: Summary;
  message?: Email;
  draft: Draft = emptyDraft();
  pending?: Pending;
  threaded = false;
  sort = "newest";
  expanded = new Set<string>();
  private channel = new BroadcastChannel("homemail-session");
  private timer = 0;
  private draftWrites = Promise.resolve();
  links: { name: string; url: string }[] = [];
  async ngOnInit() {
    this.channel.onmessage = () => location.reload();
    await this.work(async () => {
      try {
        await this.account();
      } catch (e) {
        if ((e as Error).message !== "Sign in") throw e;
      } finally {
        this.ready = true;
      }
    });
    this.timer = window.setInterval(() => {
      if (!document.hidden && this.owner && !this.busy && this.view === "list")
        void this.work(() => this.refresh(), false);
    }, 30000);
  }
  ngOnDestroy() {
    this.channel.close();
    clearInterval(this.timer);
    this.release();
  }
  async work(fn: () => Promise<void>, clear = true) {
    if (this.busy) return;
    this.busy = true;
    if (clear) {
      this.error = "";
      this.notice = "";
    }
    this.change.markForCheck();
    try {
      await fn();
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
      if (
        e instanceof HttpError &&
        (e.status === 401 || e.message === "Account changed in another tab")
      ) {
        this.release();
        this.owner = "";
        setOwner("");
        this.view = "list";
      }
    } finally {
      this.busy = false;
      this.change.markForCheck();
    }
  }
  async account() {
    const a = await api<Account>("account");
    this.owner = a.owner;
    setOwner(a.owner);
    this.people = a.people;
    this.folders = a.folders;
    this.pending = await cached([this.owner, "pending"]);
    this.draft = (await cached<Draft>([this.owner, "draft"])) ?? emptyDraft();
    if (this.pending || this.draft.text || this.draft.to || this.draft.subject)
      this.view = "compose";
    await this.load("INBOX", false);
  }
  login() {
    return this.work(async () => {
      await api(
        "login",
        {},
        JSON.stringify({ name: this.name, password: this.password }),
      );
      this.password = "";
      this.channel.postMessage("login");
      await this.account();
    });
  }
  logout() {
    return this.work(async () => {
      await api("logout", {}, "");
      await this.draftWrites;
      await clearPrivate();
      this.channel.postMessage("logout");
      this.release();
      this.owner = "";
      setOwner("");
      this.name = "";
      this.password = "";
      this.people = [];
      this.folders = [];
      this.box = { since: 0, validity: 0, items: [] };
      this.draft = emptyDraft();
      this.pending = undefined;
      this.view = "list";
      this.filterBody.clear();
      this.query = "";
    });
  }
  async load(folder: string, reset = true) {
    this.release();
    this.folder = folder;
    this.expanded.clear();
    this.query = "";
    this.filterBody.clear();
    if (reset) this.view = "list";
    this.box = (await cached<FolderCache>([this.owner, "folder", folder])) ?? {
      since: 0,
      validity: 0,
      items: [],
    };
    this.change.markForCheck();
    await this.refresh();
  }
  async refresh() {
    const updated = await sync(this.owner, this.folder, this.box);
    await save([this.owner, "folder", this.folder], updated);
    this.box = updated;
    for (const m of updated.items) {
      if (!this.filterBody.has(m.uid)) {
        const text = await cached<string>([
          this.owner,
          "text",
          this.folder,
          String(updated.validity),
          String(m.uid),
        ]);
        this.filterBody.set(m.uid, text ?? "");
      }
    }
  }
  groups() {
    const q = this.query.trim().toLowerCase();
    const rows = this.box.items.filter(
      (v) =>
        !q ||
        [v.from, v.to, v.subject, this.filterBody.get(v.uid)]
          .join(" ")
          .toLowerCase()
          .includes(q),
    );
    if (this.sort === "oldest") rows.reverse();
    if (this.sort === "sender")
      rows.sort((a, b) => this.who(a).localeCompare(this.who(b)));
    const byId = new Map(
      this.box.items.filter((v) => v.id).map((v) => [v.id, v]),
    );
    const threads = new Map<string, Summary[]>();
    for (const row of rows) {
      let root = row.id || String(row.uid);
      if (this.threaded) {
        let parent = row.parent;
        const seen = new Set([root]);
        while (parent && !seen.has(parent)) {
          seen.add(parent);
          root = parent;
          parent = byId.get(parent)?.parent ?? "";
        }
      } else root = String(row.uid);
      const group = threads.get(root);
      if (group) group.push(row);
      else threads.set(root, [row]);
    }
    return Array.from(threads, ([id, items]) => ({ id, items }));
  }
  toggle(id: string) {
    if (this.expanded.has(id)) this.expanded.delete(id);
    else this.expanded.add(id);
  }
  who(s: Summary) {
    return this.folder === "Sent" || this.folder === "Drafts" ? s.to : s.from;
  }
  date(s: string) {
    const d = new Date(s);
    return isNaN(+d)
      ? ""
      : d.toLocaleDateString(undefined, { month: "short", day: "numeric" });
  }
  release() {
    for (const a of this.links) URL.revokeObjectURL(a.url);
    this.links = [];
    this.message = undefined;
    this.selected = undefined;
  }
  body(m: Email) {
    return (
      m.text ??
      (m.html ?? "")
        .replace(/<style\b[^>]*>[\s\S]*?<\/style>/gi, "")
        .replace(/<[^>]*>/g, " ")
        .replace(/&nbsp;/gi, " ")
        .trim()
    );
  }
  async open(s: Summary) {
    this.release();
    const m = await read(this.owner, this.folder, this.box.validity, s.uid);
    if (
      this.folder === "Drafts" &&
      (this.draft.text || this.draft.subject || this.draft.to) &&
      this.draft.previous !== s.uid
    )
      throw new Error("Save the current draft first");
    const body = this.body(m);
    await save(
      [
        this.owner,
        "text",
        this.folder,
        String(this.box.validity),
        String(s.uid),
      ],
      body,
    );
    this.filterBody.set(s.uid, body);
    this.message = m;
    this.selected = s;
    this.links = m.attachments.map((a) => ({
      name: a.filename || "Attachment",
      url: URL.createObjectURL(
        new Blob([a.content as ArrayBuffer], {
          type: "application/octet-stream",
        }),
      ),
    }));
    if (this.folder === "Drafts") {
      this.draft = {
        to: (m.to ?? []).map((v) => v.address).join(", "),
        subject: m.subject ?? "",
        text: body,
        previous: s.uid,
        parent: m.inReplyTo ?? "",
        ref: m.references ?? "",
        files: this.filesFrom(m),
      };
      this.view = "compose";
      this.changed();
    } else {
      this.view = "message";
      if (!(s.flags & 1)) {
        await api(
          "seen",
          {
            folder: this.folder,
            uid: s.uid,
            validity: this.box.validity,
            seen: true,
          },
          "",
        );
        s.flags |= 1;
      }
    }
  }
  show(s: Summary) {
    return this.work(() => this.open(s));
  }
  choose(f: string) {
    return this.work(() => this.load(f));
  }
  composeNew() {
    this.view = "compose";
    this.notice = "";
  }
  reply(forward = false) {
    if (!this.message) return;
    if (this.draft.text || this.draft.subject || this.pending) {
      this.error = "Save the current draft first";
      return;
    }
    const m = this.message;
    this.draft = {
      ...emptyDraft(),
      to: forward ? "" : (m.replyTo?.[0]?.address ?? m.from?.address ?? ""),
      subject: (forward ? "Fwd: " : "Re: ") + (m.subject ?? ""),
      text:
        "\n\n" +
        this.body(m)
          .split("\n")
          .map((l) => "> " + l)
          .join("\n"),
      files: forward ? this.filesFrom(m) : [],
      parent: forward ? "" : (m.messageId ?? ""),
      ref: forward ? "" : [m.references, m.messageId].filter(Boolean).join(" "),
    };
    this.view = "compose";
    this.changed();
  }
  changed() {
    const key = [this.owner, "draft"];
    const copy = structuredClone(this.draft);
    this.draftWrites = this.draftWrites
      .then(() => save(key, copy))
      .catch(() => {
        this.error = "Could not save the draft on this device";
        this.change.markForCheck();
      });
  }
  filesFrom(m: Email) {
    return m.attachments.map(
      (a) =>
        new File([a.content as ArrayBuffer], a.filename || "attachment", {
          type: a.mimeType,
        }),
    );
  }
  attach(files: FileList | null) {
    const chosen = Array.from(files ?? []);
    if (chosen.some((f) => f.size > 24576)) {
      this.error = "Attachments must be 24 KiB or smaller";
      return;
    }
    this.draft.files = files ? [...(this.draft.files ?? []), ...chosen] : [];
    this.changed();
  }
  submit(route: "draft" | "send") {
    return this.work(async () => {
      let pending = this.pending;
      if (!pending) {
        const data = await compose(this.owner, this.draft);
        if (route === "send" && !data.to) throw new Error("Choose a recipient");
        pending = {
          ...data,
          route,
          token: crypto.randomUUID(),
          previous: this.draft.previous,
        };
        await save([this.owner, "pending"], pending);
        this.pending = pending;
      }
      const p = pending;
      try {
        await api(
          p.route,
          { to: p.to, previous: p.previous, token: p.token },
          p.raw,
        );
      } catch (e) {
        if (e instanceof HttpError && [400, 409, 413].includes(e.status)) {
          await save([this.owner, "pending"], undefined);
          this.pending = undefined;
          if (e.message === "Draft has changed on another device") {
            this.draft.previous = 0;
            this.changed();
          }
        }
        throw e;
      }
      await this.draftWrites;
      await save([this.owner, "draft"], undefined);
      await save([this.owner, "pending"], undefined);
      this.pending = undefined;
      this.draft = emptyDraft();
      await this.load(p.route === "draft" ? "Drafts" : "Sent");
      this.notice = p.route === "draft" ? "Draft saved" : "Message sent";
    });
  }
  folderName(name: string) {
    if (name === "INBOX") return "Inbox";
    return name.replace(/&([A-Za-z0-9+,]*)-/g, (original, encoded: string) => {
      if (!encoded) return "&";
      try {
        return new TextDecoder("utf-16be", { fatal: true }).decode(
          Uint8Array.from(atob(encoded.replaceAll(",", "/")), (c) =>
            c.charCodeAt(0),
          ),
        );
      } catch {
        return original;
      }
    });
  }
  unread() {
    return this.work(async () => {
      if (!this.selected) return;
      await api(
        "seen",
        {
          folder: this.folder,
          uid: this.selected.uid,
          validity: this.box.validity,
          seen: false,
        },
        "",
      );
      await this.load(this.folder);
    });
  }
  move(to: string) {
    return this.work(async () => {
      if (this.selected) {
        await api(
          "move",
          {
            folder: this.folder,
            uid: this.selected.uid,
            validity: this.box.validity,
            to,
          },
          "",
        );
        await this.load(this.folder);
      }
    });
  }
  refreshClick() {
    return this.work(() => this.refresh());
  }
}
bootstrapApplication(HomeMail).catch(console.error);
