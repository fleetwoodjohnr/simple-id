import { useEffect, useState, useRef, type FormEvent } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import {
  LayoutDashboard,
  Search,
  FolderClosed,
  FileSearch,
  NotebookPen,
  Network,
  CalendarDays,
  FileText,
  Database,
  Settings,
  Lock,
  Plus,
  ArrowRight,
  ShieldCheck,
  Sun,
  Moon,
  Check,
  BookOpen,
} from "lucide-react";
import { type View, levels, review, match, normalize, report } from "./model";
import { generate, formats, save } from "./export";
import { Audit, LocalCheck } from "./Privacy";
import { Mail, Phone, Globe, Users, Footprints } from "lucide-react";
import Graph from "./Graph";
import logo from "../icon.svg";
import "./style.css";
const menu = {
  Overview: LayoutDashboard,
  Investigations: FolderClosed,
  Search: Search,
  "Public Records": FileSearch,
  Entities: Users,
  Notebook: NotebookPen,
  "Digital Footprint": Footprints,
  "Email Intelligence": Mail,
  "Phone Intelligence": Phone,
  "Domain Intelligence": Globe,
  "Privacy Audit": ShieldCheck,
  "Relationship Graph": Network,
  Timeline: CalendarDays,
  Reports: FileText,
  "Data Sources": Database,
  Settings: Settings,
};
type Page = keyof typeof menu;
const brand = (
  <div className="brand">
    <img src={logo} width="34" alt="" />
    Simple-ID
  </div>
);
function values(e: FormEvent<HTMLFormElement>) {
  e.preventDefault();
  return Object.fromEntries(new FormData(e.currentTarget)) as Record<
    string,
    string
  >;
}
function parseFacts(text: string) {
  try {
    const value = JSON.parse(text);
    if (value && typeof value === "object")
      return value as Record<string, unknown>;
  } catch {}
  return { observation: text };
}
function App() {
  const [exists, setExists] = useState<boolean>();
  const [view, set] = useState<View>();
  const [error, alert] = useState("");
  const [busy, wait] = useState(false);
  const [page, go] = useState<Page>("Overview");
  const [dark, theme] = useState(() =>
    localStorage.theme
      ? localStorage.theme === "dark"
      : matchMedia("(prefers-color-scheme:dark)").matches,
  );
  const [query, filter] = useState("");
  const [id, select] = useState(0);
  const [provider, choose] = useState("SEC");
  const [hide, redact] = useState(true);
  const [only, verified] = useState(false);
  const [format, change] = useState("pdf");
  const version = useRef(0);
  function lock() {
    version.current++;
    set(undefined);
    alert("");
    filter("");
    select(0);
    go("Overview");
    redact(true);
    wait(false);
    void invoke("lock");
  }
  useEffect(() => {
    invoke<boolean>("initialized")
      .then(setExists)
      .catch(() => alert("Open Simple-ID in the desktop application."));
  }, []);
  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
  }, [dark]);
  useEffect(() => {
    if (!view) return;
    const token = view.token;
    let last = Date.now(),
      touch = last;
    const check = () => {
      if (Date.now() - last >= 600000) {
        lock();
        return false;
      }
      return true;
    };
    const activity = (e: Event) => {
      if (!check()) return;
      last = Date.now();
      if (last - touch > 15000) {
        touch = last;
        invoke("action", { op: "touch", data: {}, token, case: "" }).catch(
          lock,
        );
      }
      if (e instanceof KeyboardEvent && (e.metaKey || e.ctrlKey)) {
        if (e.key === "l") {
          e.preventDefault();
          lock();
        }
        if (e.key === "k") {
          e.preventDefault();
          go("Search");
          setTimeout(() => document.getElementById("search")?.focus(), 50);
        }
      }
    };
    const timer = setInterval(check, 1000);
    window.addEventListener("keydown", activity);
    window.addEventListener("pointerdown", activity);
    return () => {
      clearInterval(timer);
      window.removeEventListener("keydown", activity);
      window.removeEventListener("pointerdown", activity);
    };
  }, [view?.token]);
  async function run(fn: () => Promise<View | void>, next?: Page) {
    if (busy) return;
    const n = version.current;
    wait(true);
    alert("");
    try {
      const x = await fn();
      if (version.current !== n) return;
      if (x) {
        set(x);
        setExists(true);
        filter("");
        if (next) {
          go(next);
          select(0);
        }
      } else alert("Export saved.");
    } catch (err) {
      if (version.current === n) {
        if (String(err) === "Workspace locked") lock();
        else alert(String(err));
      }
    } finally {
      if (version.current === n) wait(false);
    }
  }
  const notice = (error || busy) && (
    <div role="status" className="notice">
      {busy ? "Working…" : error}
      <button onClick={() => alert("")} aria-label="Dismiss">
        ×
      </button>
    </div>
  );
  if (!view || view.recovery)
    return (
      <main className="welcome">
        <article>
          {brand}
          {view?.recovery ? (
            <>
              <h1>Save your recovery key</h1>
              <p>
                This key unlocks your whole workspace. Keep a copy somewhere
                secure. It will only appear once.
              </p>
              <pre>{view.recovery}</pre>
              <button
                className="primary"
                onClick={() => set({ ...view, recovery: undefined })}
              >
                I saved my key <Check />
              </button>
            </>
          ) : (
            <>
              <h1>
                {exists ? "Unlock your workspace" : "Create a secure workspace"}
              </h1>
              <p>
                {exists
                  ? "Use your password or recovery key to open your investigations."
                  : "Investigations and evidence stay encrypted on this device. Choose a password of at least 12 characters."}
              </p>
              <form
                onSubmit={(e) => {
                  const { password, confirm } = values(e);
                  if (!exists && password !== confirm)
                    return alert("Passwords differ.");
                  void run(() =>
                    invoke("unlock", { password, create: !exists }),
                  );
                }}
              >
                <label>
                  {exists ? "Password or recovery key" : "Password"}
                  <input
                    name="password"
                    autoComplete="off"
                    type="password"
                    required
                    minLength={12}
                  />
                </label>
                {exists === false && (
                  <label>
                    Confirm password
                    <input
                      type="password"
                      name="confirm"
                      required
                      autoComplete="off"
                    />
                  </label>
                )}
                <button
                  className="primary"
                  disabled={busy || exists === undefined}
                >
                  {exists ? "Unlock" : "Create workspace"} <ArrowRight />
                </button>
              </form>
            </>
          )}
          <footer>
            <ShieldCheck /> Local storage · No telemetry
          </footer>
        </article>
        {notice}
      </main>
    );
  const { rows, cases, active, token } = view;
  const current = cases.find((c) => c.id === active);
  const evidence = rows.filter((r) => ["source", "manual"].includes(r.kind));
  const links = rows.filter((r) => r.kind === "link");
  const checked = evidence.filter(
    (r) => review(rows, r.id)?.confidence === "Verified",
  );
  const visible = evidence.filter((r) =>
    normalize(query)
      .split(" ")
      .every((q) =>
        normalize([r.name, r.text, r.identifier, r.source].join(" ")).includes(
          q,
        ),
      ),
  );
  const item = visible.find((r) => r.id === id) ?? visible[0];
  const assessment = item && review(rows, item.id);
  const preview = report(rows, hide, only);
  function action(op: string, data: object, next?: Page) {
    void run(
      () => invoke<View>("action", { op, data, case: active ?? "", token }),
      next,
    );
  }
  const pick = (n: number) => {
    filter("");
    select(n);
    go("Public Records");
  };
  const add = (
    <button className="primary" onClick={() => go("Investigations")}>
      <Plus /> New investigation
    </button>
  );
  const sourceList = (
    <article>
      <h2>Organization registries</h2>
      {[
        ["SEC EDGAR", "US submissions by CIK · contact email required"],
        ["GLEIF", "Legal entity records by LEI · no key required"],
      ].map(([name, info]) => (
        <button
          className="row"
          key={name}
          onClick={() => {
            choose(name.startsWith("SEC") ? "SEC" : "GLEIF");
            go("Search");
          }}
        >
          <Database />
          <span>
            {name}
            <small>{info}</small>
          </span>
          <ArrowRight />
        </button>
      ))}
      <p>
        Free · Requests run only when submitted. Results are saved to the
        current case.
      </p>
    </article>
  );
  const caseList = (
    <article>
      <h2>Investigations</h2>
      {!cases.length && (
        <p>
          No investigations yet. Create a case to begin collecting evidence.
        </p>
      )}
      {cases.map((c) => (
        <div className="line" key={c.id}>
          <button
            disabled={c.archived}
            className="row"
            onClick={() => action("select", { id: c.id }, "Overview")}
          >
            <FolderClosed />
            <span>
              {c.name}
              <small>{c.archived ? "Archived" : c.purpose}</small>
            </span>
            {active === c.id ? <Check /> : <ArrowRight />}
          </button>
          {page === "Investigations" && (
            <button onClick={() => action("archive", { id: c.id })}>
              {c.archived ? "Restore" : "Archive"}
            </button>
          )}
        </div>
      ))}
    </article>
  );
  const list = (
    <article>
      <h2>Evidence · {visible.length}</h2>
      {visible.map((r) => (
        <button
          key={r.id}
          className={"row " + (r === item ? "chosen" : "")}
          onClick={() => pick(r.id)}
        >
          <FileSearch />
          <span>
            {r.name}
            <small>
              {r.source} · {review(rows, r.id)?.confidence ?? "Unverified"}
            </small>
          </span>
        </button>
      ))}
      {!visible.length && <p>No matching records.</p>}
    </article>
  );
  const needsCase =
    !current &&
    !["Overview", "Investigations", "Settings", "Data Sources"].includes(page);
  const toggle = () => {
    localStorage.theme = dark ? "light" : "dark";
    theme(!dark);
  };
  return (
    <div className="shell">
      <aside>
        {brand}
        <nav>
          {Object.entries(menu).map(([p, Icon]) => (
            <button
              key={p}
              aria-current={p === page ? "page" : undefined}
              onClick={() => {
                go(p as Page);
                filter("");
                alert("");
              }}
            >
              <Icon />
              {p}
            </button>
          ))}
        </nav>
        <button onClick={lock}>
          <Lock />
          Lock workspace
        </button>
      </aside>
      <main>
        <header>
          <div>
            <h1>{page}</h1>
            <small>{current?.name ?? "Local workspace"}</small>
          </div>
          <button onClick={toggle} aria-label="Switch theme">
            {dark ? <Sun /> : <Moon />}
          </button>
          {page === "Overview" && add}
        </header>
        <section key={page + active}>
          {needsCase ? (
            <article>
              <h2>Choose an investigation first</h2>
              {add}
            </article>
          ) : (
            <>
              {page === "Overview" && (
                <>
                  <div className="cards">
                    {[
                      [
                        "Active cases",
                        cases.filter((c) => !c.archived).length,
                        "Investigations",
                      ],
                      ["Saved evidence", evidence.length, "Public Records"],
                      ["Verified", checked.length, "Reports"],
                      [
                        "Awaiting review",
                        evidence.filter((r) => !review(rows, r.id)).length,
                        "Public Records",
                      ],
                    ].map(([title, value, p]) => (
                      <button key={title} onClick={() => go(p as Page)}>
                        <small>{title}</small>
                        <strong>{value}</strong>
                      </button>
                    ))}
                  </div>
                  {current && (
                    <article className="line">
                      <div>
                        <h2>{current.name}</h2>
                        {current.purpose}
                      </div>
                      <button className="primary" onClick={() => go("Search")}>
                        <Search /> Find evidence
                      </button>
                    </article>
                  )}
                  <div className="grid">
                    {caseList}
                    {sourceList}
                  </div>
                  <article>
                    <h2>Case activity</h2>
                    {!rows.length && (
                      <p>
                        Saved records, notes and review decisions appear here.
                      </p>
                    )}
                    {rows.slice(0, 8).map((r) => (
                      <p key={r.id}>
                        {r.created.slice(0, 10)} · {r.kind} · {r.name ?? r.text}
                      </p>
                    ))}
                  </article>
                </>
              )}
              {page === "Investigations" && (
                <div className="grid">
                  {caseList}
                  <article>
                    <h2>New investigation</h2>
                    <form
                      onSubmit={(e) => action("create", values(e), "Overview")}
                    >
                      <label>
                        Case name
                        <input required name="name" />
                      </label>
                      <label>
                        Authorized purpose
                        <textarea required name="purpose" />
                      </label>
                      <p>
                        For authorized research only. Do not use for employment,
                        housing, insurance or credit decisions.
                      </p>
                      <button className="primary">Create investigation</button>
                    </form>
                    <hr />
                    <h2>Encrypted case packages</h2>
                    <p>
                      Use a separate password for a full backup, including
                      notes. Import creates a new case. Only import trusted
                      files. Review all imported claims.
                    </p>
                    <form
                      onSubmit={(e) => {
                        const importing =
                          (e.nativeEvent as SubmitEvent).submitter?.id ===
                          "restore";
                        const { password } = values(e);
                        e.currentTarget.reset();
                        void run(
                          () =>
                            invoke<View>("package_case", {
                              token,
                              password,
                              importing,
                            }),
                          "Overview",
                        );
                      }}
                    >
                      <label>
                        Package password
                        <input
                          type="password"
                          autoComplete="off"
                          minLength={12}
                          name="password"
                          required
                        />
                      </label>
                      <div className="line">
                        <button disabled={!current}>
                          Back up current case
                        </button>
                        <button id="restore">Import copy</button>
                      </div>
                    </form>
                  </article>
                </div>
              )}
              {page === "Search" && (
                <>
                  <label>
                    Search saved evidence
                    <input
                      id="search"
                      type="search"
                      placeholder="Name, identifier, source or observation"
                      value={query}
                      onChange={(e) => filter(e.target.value)}
                    />
                  </label>
                  {query && list}
                  <div className="grid">
                    <article>
                      <h2>Look up an organization</h2>
                      <form
                        onSubmit={(e) =>
                          action(
                            "lookup",
                            { ...values(e), provider, organization: true },
                            "Public Records",
                          )
                        }
                      >
                        <label>
                          Source
                          <select
                            value={provider}
                            onChange={(e) => choose(e.target.value)}
                          >
                            <option>SEC</option>
                            <option>GLEIF</option>
                          </select>
                        </label>
                        <label>
                          {provider === "SEC"
                            ? "Central Index Key (CIK)"
                            : "Legal Entity Identifier (LEI)"}
                          <input name="identifier" required key={provider} />
                        </label>
                        {provider === "SEC" && (
                          <label>
                            Administrator email sent to SEC
                            <input required type="email" name="contact" />
                          </label>
                        )}
                        <label>
                          <input type="checkbox" required /> I am authorized to
                          research this organization and send the fields above
                          to {provider}.
                        </label>
                        <button className="primary" disabled={busy}>
                          Retrieve and save
                        </button>
                      </form>
                    </article>
                    <article>
                      <h2>Record evidence manually</h2>
                      <form
                        onSubmit={(e) =>
                          action("manual", values(e), "Public Records")
                        }
                      >
                        {["name", "identifier", "source", "url", "date"].map(
                          (n, i) => (
                            <label key={n}>
                              {
                                [
                                  "Entity name",
                                  "Identifier or alias",
                                  "Source",
                                  "Source URL",
                                  "Event date",
                                ][i]
                              }
                              <input
                                name={n}
                                required={i === 0 || i === 2}
                                type={
                                  i === 4 ? "date" : i === 3 ? "url" : "text"
                                }
                              />
                            </label>
                          ),
                        )}
                        <label>
                          Observation
                          <textarea name="text" required />
                        </label>
                        <button>Save evidence</button>
                      </form>
                    </article>
                  </div>
                </>
              )}
              {page === "Public Records" && (
                <div className="grid">
                  {list}
                  {item ? (
                    <article key={item.id}>
                      <small>
                        Record #{item.id} · {item.created.slice(0, 10)}
                      </small>
                      <h2>{item.name}</h2>
                      <p>
                        {item.source}
                        {item.identifier && " · " + item.identifier}
                      </p>
                      {item.url}
                      {item.kind === "source" ? (
                        <dl>
                          {Object.entries(parseFacts(item.text)).map(
                            ([field, value]) => (
                              <div key={field}>
                                <dt>{field}</dt>
                                <dd>{String(value ?? "Unavailable")}</dd>
                              </div>
                            ),
                          )}
                        </dl>
                      ) : (
                        <pre>{item.text}</pre>
                      )}
                      {item.sha256 && <small>SHA-256 · {item.sha256}</small>}
                      {evidence
                        .filter((r) => r.id !== item.id && match(item, r))
                        .map((r) => (
                          <button
                            key={r.id}
                            className="row"
                            onClick={() => pick(r.id)}
                          >
                            #{r.id} · {match(item, r)}
                          </button>
                        ))}
                      <h3>{assessment?.confidence ?? "Unverified"}</h3>
                      <p>{assessment?.text}</p>
                      {assessment && (
                        <small>
                          {assessment.quality} · {assessment.credibility}
                        </small>
                      )}
                      <details>
                        <summary>Review history</summary>
                        {rows
                          .filter(
                            (r) =>
                              r.kind === "review" && r.evidence === item.id,
                          )
                          .map((r) => (
                            <p key={r.id}>
                              {r.created.slice(0, 10)} · {r.confidence} ·{" "}
                              {r.text}
                            </p>
                          ))}
                      </details>
                      <form
                        onSubmit={(e) =>
                          action("review", { ...values(e), evidence: item.id })
                        }
                      >
                        <label>
                          Review decision
                          <select name="confidence">
                            {levels.map((s) => (
                              <option key={s}>{s}</option>
                            ))}
                          </select>
                        </label>
                        <label>
                          Source reliability
                          <select name="quality">
                            {[
                              "F · Unknown",
                              "A · Reliable",
                              "B · Usually reliable",
                              "C · Fairly reliable",
                              "D · Usually unreliable",
                              "E · Unreliable",
                            ].map((s) => (
                              <option key={s}>{s}</option>
                            ))}
                          </select>
                        </label>
                        <label>
                          Information credibility
                          <select name="credibility">
                            {[
                              "6 · Unknown",
                              "1 · Confirmed independently",
                              "2 · Probably true",
                              "3 · Possibly true",
                              "4 · Doubtful",
                              "5 · Improbable",
                            ].map((s) => (
                              <option key={s}>{s}</option>
                            ))}
                          </select>
                        </label>
                        <label>
                          Supporting evidence and limitations
                          <textarea name="text" required />
                        </label>
                        <button className="primary">Record assessment</button>
                      </form>
                    </article>
                  ) : (
                    <article>
                      <h2>Collect your first record</h2>
                      <button onClick={() => go("Search")}>
                        Search sources
                      </button>
                    </article>
                  )}
                </div>
              )}
              {page === "Notebook" && (
                <div className="grid">
                  <article>
                    <h2>New entry</h2>
                    <form
                      onSubmit={(e) => {
                        action("note", values(e));
                        e.currentTarget.reset();
                      }}
                    >
                      <label>
                        Category
                        <select name="name">
                          {[
                            "Finding",
                            "Assumption",
                            "Uncertainty",
                            "Alternative explanation",
                            "Intelligence gap",
                            "Authorization",
                          ].map((s) => (
                            <option key={s}>{s}</option>
                          ))}
                        </select>
                      </label>
                      <label>
                        Notes
                        <textarea required name="text" rows={6} />
                      </label>
                      <button>Save entry</button>
                    </form>
                  </article>
                  <article>
                    <h2>Analyst notebook</h2>
                    {rows
                      .filter((r) => r.kind === "note")
                      .map((r) => (
                        <div key={r.id}>
                          <h3>
                            <BookOpen /> {r.name}
                          </h3>
                          <pre>{r.text}</pre>
                        </div>
                      ))}
                  </article>
                </div>
              )}
              {page === "Relationship Graph" && (
                <>
                  <article>
                    <h2>Document a connection</h2>
                    <form
                      onSubmit={(e) => {
                        const v = values(e);
                        const record = evidence.find(
                          (r) => r.id === Number(v.evidence),
                        );
                        action("link", {
                          ...v,
                          name: record?.name,
                          evidence: record?.id,
                        });
                      }}
                    >
                      <label>
                        Supporting record
                        <select required name="evidence">
                          {evidence.map((r) => (
                            <option key={r.id} value={r.id}>
                              #{r.id} {r.name} · {r.source}
                            </option>
                          ))}
                        </select>
                      </label>
                      <label>
                        Relationship
                        <input name="text" required />
                      </label>
                      <label>
                        Related organization
                        <input required name="target" />
                      </label>
                      <button disabled={!evidence.length}>
                        Add documented link
                      </button>
                    </form>
                  </article>
                  {links.length > 0 && (
                    <article>
                      <Graph
                        onSave={(ext, bytes) =>
                          run(() => save(token, ext, bytes))
                        }
                        links={links}
                        pick={pick}
                      />
                      {links.map((l) => (
                        <button
                          key={l.id}
                          className="row"
                          onClick={() => pick(l.evidence!)}
                        >
                          {l.name} → {l.text} → {l.target} [#{l.evidence}]
                        </button>
                      ))}
                    </article>
                  )}
                </>
              )}
              {page === "Timeline" && (
                <article>
                  <h2>Evidence chronology</h2>
                  <p>Undated records use their collection date.</p>
                  {evidence
                    .sort((a, b) =>
                      (b.date || b.created).localeCompare(a.date || a.created),
                    )
                    .map((r) => (
                      <button
                        key={r.id}
                        className="row"
                        onClick={() => pick(r.id)}
                      >
                        {(r.date || r.created).slice(0, 10)} · {r.name} ·{" "}
                        {r.source}
                      </button>
                    ))}
                </article>
              )}
              {page === "Reports" && (
                <article>
                  <h2>Evidence report</h2>
                  <p>
                    Unrelated records are excluded. Exports are unencrypted.
                    Review the fields below before sharing.
                  </p>
                  <label>
                    <input
                      type="checkbox"
                      checked={hide}
                      onChange={(e) => redact(e.target.checked)}
                    />{" "}
                    Withhold names, links and free text
                  </label>
                  <label>
                    <input
                      type="checkbox"
                      checked={only}
                      onChange={(e) => verified(e.target.checked)}
                    />{" "}
                    Verified observations only
                  </label>
                  <div className="line">
                    <select
                      aria-label="Report format"
                      value={format}
                      onChange={(e) => change(e.target.value)}
                    >
                      {formats.map((f) => (
                        <option key={f} value={f}>
                          {f.toUpperCase()}
                        </option>
                      ))}
                    </select>
                    <button
                      className="primary"
                      disabled={!preview.length || busy}
                      onClick={() =>
                        run(() => generate(token, format, preview))
                      }
                    >
                      Export {preview.length} records
                    </button>
                  </div>
                  {preview.map((entry) => (
                    <pre key={entry.reference}>
                      {Object.entries(entry)
                        .map(([k, v]) => k + " — " + v)
                        .join("\n")}
                    </pre>
                  ))}
                </article>
              )}
              {page === "Privacy Audit" && (
                <Audit
                  rows={rows}
                  toggle={(name, done) =>
                    action("task", {
                      name,
                      text: done ? "Complete" : "Pending",
                    })
                  }
                />
              )}
              {page.endsWith("Intelligence") && <LocalCheck kind={page} />}
              {page === "Entities" && (
                <article>
                  <h2>Entity observations</h2>
                  <p>
                    Each observation stays separate until reviewed. Identical
                    names do not establish identity.
                  </p>
                  {evidence.map((r) => (
                    <button
                      className="row"
                      key={r.id}
                      onClick={() => pick(r.id)}
                    >
                      <Users />
                      <span>
                        {r.name} · {r.identifier}
                        <small>
                          {r.source} ·{" "}
                          {review(rows, r.id)?.confidence ?? "Unverified"}
                        </small>
                      </span>
                      <ArrowRight />
                    </button>
                  ))}
                </article>
              )}
              {page === "Digital Footprint" && (
                <article>
                  <h2>Authorized profile inventory</h2>
                  <p>
                    Document self-audit or consent in Notebook before recording
                    profiles. Entries stay local. No pages are fetched.
                  </p>
                  <form
                    onSubmit={(e) =>
                      action(
                        "manual",
                        { ...values(e), source: "Profile supplied by analyst" },
                        "Digital Footprint",
                      )
                    }
                  >
                    <label>
                      Profile name
                      <input required name="name" />
                    </label>
                    <label>
                      Public profile URL
                      <input
                        type="url"
                        name="url"
                        pattern="https://.+"
                        required
                      />
                    </label>
                    <label>
                      Exposure observed
                      <textarea name="text" required />
                    </label>
                    <label>
                      <input required type="checkbox" />I own this account or
                      have documented consent.
                    </label>
                    <button>Record profile</button>
                  </form>
                  {evidence
                    .filter((r) => r.source === "Profile supplied by analyst")
                    .map((r) => (
                      <button
                        key={r.id}
                        className="row"
                        onClick={() => pick(r.id)}
                      >
                        {r.name} · {r.url}
                      </button>
                    ))}
                </article>
              )}
              {page === "Data Sources" && sourceList}
              {page === "Settings" && (
                <article>
                  <h2>Appearance</h2>
                  <button onClick={toggle}>
                    Use {dark ? "light" : "dark"} theme
                  </button>
                  <h2>Privacy</h2>
                  <p>
                    Automatic lock after 10 minutes of inactivity. Use Ctrl/⌘ +
                    L to lock now or Ctrl/⌘ + K to search. Never share your
                    recovery key.
                  </p>
                  <p>Simple-ID 0.1.0 · Development build</p>
                </article>
              )}
            </>
          )}
        </section>
        {notice}
      </main>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
