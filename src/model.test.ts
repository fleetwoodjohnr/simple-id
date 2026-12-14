import { it, expect } from "vitest";
import { match, report, csvCell } from "./model";
const source = {
  id: 1,
  name: "Fictitious Å",
  kind: "manual",
  created: "2026",
  text: "Private",
  url: "https://example.invalid/private",
};
it("never confirms a name alone", () =>
  expect(match(source, { ...source, name: "Fictitious A" })).toContain(
    "unconfirmed",
  ));
it("redacts free text and links", () =>
  expect(JSON.stringify(report([source], true, false))).not.toMatch(
    /private|fictitious/i,
  ));
it("respects a later correction", () => {
  const r = {
    ...source,
    id: 2,
    kind: "review",
    evidence: 1,
    confidence: "Verified",
  };
  expect(
    report([{ ...r, id: 3, confidence: "Unrelated" }, r, source], false, false),
  ).toEqual([]);
  expect(report([r, source], false, true)).toHaveLength(1);
});
it("guards spreadsheet formulae", () => expect(csvCell(" =1")).toBe('"\' =1"'));
import { inspect } from "./Privacy";
it("normalizes phones without external queries", () =>
  expect(inspect("Phone Intelligence", "+1 202 555 0123")).toContain(
    "+12025550123",
  ));
it("rejects credentials in URLs", () =>
  expect(
    inspect("Domain Intelligence", "https://someone:pw@example.org"),
  ).toContain("Enter"));
it("extracts email domains locally", () =>
  expect(inspect("Email Intelligence", "employee@example.org")).toContain(
    "example.org",
  ));
it("does not equate a shared identifier from two different authorities", () => {
  const a = { ...source, source: "Example Authority A", identifier: "456" };
  expect(
    match(a, { ...a, name: "Unrelated", source: "Example Authority B" }),
  ).toBe("");
  expect(match(a, { ...a, name: "Updated name" })).toContain(
    "inspect revisions",
  );
});
it("leaves unverified records out of a verified-only report", () => {
  expect(report([source], false, true)).toEqual([]);
});
it("withholds reviewer notes from redacted reports", () => {
  const r = {
    ...source,
    id: 2,
    kind: "review",
    evidence: 1,
    confidence: "Moderate confidence",
    text: "Restricted review",
  };
  expect(JSON.stringify(report([r, source], true, false))).not.toContain(
    "Restricted",
  );
  expect(report([r, source], false, false)[0].assessment).toBe(
    "Restricted review",
  );
});
it("does not echo arbitrary imported metadata in redacted reports", () => {
  const record = {
    ...source,
    kind: "source",
    source: "Private",
    created: "2026-01-01T00:00:00Z Private",
  };
  const assessment = {
    ...source,
    id: 2,
    kind: "review",
    evidence: 1,
    quality: "A · Private",
    credibility: "Private",
    confidence: "Private",
  };
  const result = report([assessment, record], true, false);
  expect(result).toHaveLength(1);
  expect(JSON.stringify(result)).not.toContain("Private");
  expect(result[0].status).toBe("Unverified");
});
it("retains standard labels and UTC dates when redacting", () => {
  const record = {
    ...source,
    kind: "source",
    source: "GLEIF",
    created: "2026-01-01T00:00:00.123456Z",
  };
  const assessment = {
    ...source,
    id: 2,
    kind: "review",
    evidence: 1,
    quality: "A · Reliable",
    credibility: "2 · Probably true",
    confidence: "High confidence",
  };
  expect(report([assessment, record], true, false)[0]).toMatchObject({
    recorded: record.created,
    status: assessment.confidence,
    source: record.source,
    reliability: assessment.quality,
    credibility: assessment.credibility,
  });
});
