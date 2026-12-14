import { it, expect, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { generate, formats } from "./export";
import { report } from "./model";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
for (const ext of formats)
  it(
    "writes " + ext,
    async () => {
      const data = report(
        [
          {
            id: 1,
            kind: "manual",
            created: "2026",
            text: "Sample <script>alert(0)</script>",
          },
        ],
        false,
        false,
      );
      await generate("test", ext, data);
      const output = vi.mocked(invoke).mock.lastCall?.[1] as {
        bytes: number[];
      };
      const bytes = new Uint8Array(output.bytes);
      expect(bytes.length).toBeGreaterThan(80);
      const text = new TextDecoder().decode(bytes);
      if (ext === "pdf") expect(text.startsWith("%PDF")).toBe(true);
      if (ext === "docx") expect(text.startsWith("PK")).toBe(true);
      if (ext === "html") expect(text).not.toContain("<script>");
    },
    30000,
  );
