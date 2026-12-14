import { useEffect, useRef } from "react";
import cytoscape from "cytoscape";
import type { Row } from "./model";
export default function Graph({
  links,
  onSave,
  pick,
}: {
  links: Row[];
  onSave: (ext: string, bytes: Uint8Array) => void;
  pick: (id: number) => void;
}) {
  const instance = useRef<cytoscape.Core | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const select = useRef(pick);
  select.current = pick;
  useEffect(() => {
    if (!links.length) return;
    const nodes = new Map<string, string>();
    for (const l of links) {
      nodes.set("e" + l.evidence, l.name + " [#" + l.evidence + "]");
      nodes.set("t" + l.id, l.target!);
    }
    const cy = cytoscape({
      container: box.current,
      elements: [
        ...[...nodes].map(([id, label]) => ({ data: { id, label } })),
        ...links.map((l) => ({
          data: {
            id: String(l.id),
            source: "e" + l.evidence,
            target: "t" + l.id,
            label: l.text,
            evidence: l.evidence,
          },
        })),
      ],
      layout: { name: "circle", padding: 80 },
      style: [
        {
          selector: "node",
          style: {
            label: "data(label)",
            "background-color": "#6761da",
            color: "#808090",
            "font-size": 14,
            "text-margin-y": 5,
          },
        },
        {
          selector: "edge",
          style: {
            label: "data(label)",
            "curve-style": "bezier",
            "target-arrow-shape": "triangle",
            "font-size": 12,
            "text-background-color": "#fff",
            "text-background-opacity": 1,
          },
        },
      ],
    });
    instance.current = cy;
    cy.on("tap", "edge", (e) => select.current(e.target.data("evidence")));
    return () => {
      instance.current = null;
      cy.destroy();
    };
  }, [links]);
  function download(ext: string) {
    const cy = instance.current;
    if (!cy) return;
    if (ext === "png") {
      const encoded = cy.png({
        full: true,
        bg: "white",
        maxWidth: 2400,
        maxHeight: 2400,
        output: "base64",
      });
      onSave(
        ext,
        Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0)),
      );
      return;
    }
    const bounds = cy.elements().boundingBox();
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("xmlns", "http://www.w3.org/2000/svg");
    svg.setAttribute(
      "viewBox",
      [bounds.x1 - 20, bounds.y1 - 20, bounds.w + 40, bounds.h + 40].join(" "),
    );
    const add = (
      tag: string,
      props: Record<string, number | string>,
      label = "",
    ) => {
      const el = document.createElementNS(svg.namespaceURI, tag);
      for (const [key, v] of Object.entries(props))
        el.setAttribute(key, String(v));
      el.textContent = label;
      svg.appendChild(el);
    };
    add("rect", {
      x: bounds.x1 - 20,
      y: bounds.y1 - 20,
      width: bounds.w + 40,
      height: bounds.h + 40,
      fill: "white",
    });
    cy.edges().forEach((edge) => {
      const a = edge.source().position(),
        b = edge.target().position();
      add("line", { x1: a.x, y1: a.y, x2: b.x, y2: b.y, stroke: "#888" });
      add(
        "text",
        { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 - 5, "text-anchor": "middle" },
        edge.data("label"),
      );
    });
    cy.nodes().forEach((node) => {
      const { x, y } = node.position();
      add("circle", { cx: x, cy: y, r: 14, fill: "#6761da" });
      add(
        "text",
        { x, y: y + 35, "text-anchor": "middle" },
        node.data("label"),
      );
    });
    onSave(ext, new TextEncoder().encode(svg.outerHTML));
  }
  return (
    <>
      <div className="graph" ref={box} />
      <p>Exports include visible names and links in plain form.</p>
      <div className="line">
        <button onClick={() => download("png")}>Save PNG</button>
        <button onClick={() => download("svg")}>Save SVG</button>
      </div>
    </>
  );
}
