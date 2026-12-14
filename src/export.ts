import { invoke } from "@tauri-apps/api/core";
import { csvCell, type report } from "./model";
export function save(token: string, ext: string, bytes: Uint8Array) {
  return invoke<void>("export", { token, ext, bytes: Array.from(bytes) });
}
export const formats = ["pdf", "docx", "md", "html", "csv", "json"];
export async function generate(
  token: string,
  ext: string,
  items: ReturnType<typeof report>,
) {
  const title = "Simple-ID · Evidence report";
  const lines = [
    title,
    "Analyst assessments apply only to the cited observations. Coverage may be incomplete.",
    ...items.map((item) =>
      Object.entries(item)
        .map(([k, v]) => k + " — " + v)
        .join("\n"),
    ),
  ];
  let output: string;
  switch (ext) {
    case "pdf": {
      const pdf = (await import("pdfmake/build/pdfmake")).default;
      const fonts = (await import("pdfmake/build/vfs_fonts")).default;
      const doc = pdf.createPdf(
        {
          content: lines.map((text, i) => ({
            text,
            fontSize: i ? 10 : 20,
            marginBottom: 14,
          })),
        },
        undefined,
        undefined,
        fonts,
      );
      return save(
        token,
        ext,
        await new Promise<Uint8Array>((resolve) => doc.getBuffer(resolve)),
      );
    }
    case "docx": {
      const { Document, Paragraph, Packer } = await import("docx");
      const doc = new Document({
        sections: [
          {
            children: lines.flatMap((line) =>
              line
                .split("\n")
                .map((s) => new Paragraph(s))
                .concat(new Paragraph("")),
            ),
          },
        ],
      });
      return save(
        token,
        ext,
        new Uint8Array(await (await Packer.toBlob(doc)).arrayBuffer()),
      );
    }
    case "json":
      output = JSON.stringify(items, null, 2);
      break;
    case "html":
      output =
        '<!doctype html><meta charset="utf-8"><title>Evidence</title><pre>' +
        lines.join("\n\n").replaceAll("&", "&amp;").replaceAll("<", "&lt;") +
        "</pre>";
      break;
    case "csv":
      output = [Object.keys(items[0]), ...items.map((x) => Object.values(x))]
        .map((row) => row.map(csvCell).join(","))
        .join("\r\n");
      break;
    default:
      output = lines
        .join("\n\n")
        .split("\n")
        .map((s) => "    " + s)
        .join("\n");
  }
  return save(token, ext, new TextEncoder().encode(output));
}
