/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Checks the themes in ports/servoshell/desktop/chrome.html against WCAG AA: node support/armature/check-chrome-themes.mjs
import { readFileSync } from "node:fs";

const page = readFileSync(new URL("../../ports/servoshell/desktop/chrome.html", import.meta.url), "utf8");
const block = page.slice(page.indexOf("/* THEMES-BEGIN */"), page.indexOf("/* THEMES-END */"));
const THEMES = new Function(block.replace("/* THEMES-BEGIN */", "") + "; return THEMES;")();

const lin = v => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const lum = h => {
  const n = parseInt(h.slice(1), 16);
  return 0.2126 * lin((n >> 16) / 255) + 0.7152 * lin(((n >> 8) & 255) / 255) + 0.0722 * lin((n & 255) / 255);
};
const ratio = (a, b) => {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};
const lstar = h => {
  const y = lum(h);
  return y > 216 / 24389 ? 116 * Math.cbrt(y) - 16 : (24389 / 27) * y;
};

const HEX = /^#[0-9a-f]{6}$/;
const KEYS = ["frame", "toolbar", "ground", "raised", "hover", "active", "field", "line", "lineStrong", "text", "dim",
  "faint", "disabled", "textOnActive", "accent", "accentFill", "accentFillHover", "onAccent", "attention",
  "dangerFill", "onDanger", "selection", "onTint"];
const BANDS = ["light", "light", "light", "light", "mid", "mid", "mid", "mid", "dark", "dark", "dark", "dark"];

const failures = [];
const rows = [];
const fail = (id, pair, got, need) => failures.push(`${id}\t${pair}\t${got}\t${need}`);

if (THEMES.length !== 12) fail("*", "theme count", THEMES.length, 12);
if (new Set(THEMES.map(t => t.id)).size !== THEMES.length) fail("*", "unique ids", "duplicate", "unique");

THEMES.forEach((t, i) => {
  const c = t.colors;
  let minText = Infinity, minUi = Infinity, fillNote = "fill";
  for (const k of KEYS) if (!HEX.test(c[k] || "")) fail(t.id, k, c[k], "#rrggbb");
  for (const k of ["routes", "tints"])
    if (!Array.isArray(c[k]) || c[k].length !== 6 || !c[k].every(v => HEX.test(v))) fail(t.id, k, "bad", "6 hex colours");
  if (!/^rgba\(/.test(c.shadow || "")) fail(t.id, "shadow", c.shadow, "rgba()");
  if (!["light", "dark"].includes(t.scheme)) fail(t.id, "scheme", t.scheme, "light|dark");
  if (t.band !== BANDS[i]) fail(t.id, "band order", t.band, BANDS[i]);
  if (!t.name || !t.note) fail(t.id, "name/note", "missing", "present");
  if (failures.some(f => f.startsWith(t.id + "\t"))) return;

  const need = (fgName, fg, bgName, bg, min, ui) => {
    const r = ratio(fg, bg);
    if (r < min) fail(t.id, `${fgName} on ${bgName}`, r.toFixed(2), `>=${min}`);
    if (ui) minUi = Math.min(minUi, r); else minText = Math.min(minText, r);
    return r;
  };
  const on = (fg, bgs, min, ui) => bgs.forEach(b => need(fg, c[fg], b, c[b], min, ui));

  on("text", ["frame", "toolbar", "ground", "raised", "hover", "active", "field", "selection"], 4.5);
  on("dim", ["frame", "toolbar", "ground", "raised", "hover", "field"], 4.5);
  on("faint", ["frame", "toolbar", "ground", "raised", "field"], 4.5);
  on("textOnActive", ["active"], 4.5);
  on("onAccent", ["accentFill", "accentFillHover"], 4.5);
  on("onDanger", ["dangerFill"], 4.5);
  on("attention", ["ground", "toolbar"], 4.5);
  on("accent", ["ground", "toolbar", "raised", "field"], 4.5);
  c.tints.forEach((tint, n) => need("onTint", c.onTint, `tints[${n}]`, tint, 4.5));

  on("accent", ["frame", "hover", "active"], 3, true);
  on("lineStrong", ["toolbar", "ground", "field", "raised"], 3, true);
  c.routes.forEach((r, n) => ["ground", "frame", "toolbar"].forEach(b => need(`routes[${n}]`, r, b, c[b], 3, true)));
  for (const b of ["ground", "toolbar"]) {
    const r = ratio(c.accentFill, c[b]);
    if (r >= 3) { minUi = Math.min(minUi, r); continue; }
    // A fill below 3:1 is allowed only when lineStrong can outline it.
    if (ratio(c.lineStrong, c[b]) >= 3) fillNote = "lineStrong border";
    else fail(t.id, `accentFill vs ${b}`, r.toFixed(2), ">=3 (or lineStrong border)");
  }

  const sane = (a, b, min) => {
    const r = ratio(c[a], c[b]);
    if (r < min) fail(t.id, `${a} vs ${b}`, r.toFixed(3), `>=${min}`);
  };
  sane("frame", "toolbar", 1.08);
  sane("hover", "ground", 1.03);
  sane("active", "hover", 1.03);

  const L = lstar(c.ground);
  const okBand = t.band === "light" ? L >= 88 : t.band === "dark" ? L <= 22 : (L >= 34 && L <= 48) || (L >= 64 && L <= 78);
  if (!okBand) fail(t.id, "ground L*", L.toFixed(1), { light: ">=88", mid: "34-48 or 64-78", dark: "<=22" }[t.band]);
  const polarity = lum(c.text) > lum(c.ground) ? "dark" : "light";
  if (t.scheme !== polarity) fail(t.id, "scheme vs text polarity", t.scheme, polarity);

  rows.push([t.id, t.band, t.scheme, L.toFixed(1), minText.toFixed(2), minUi.toFixed(2), fillNote]);
});

if (failures.length) {
  console.log("theme\tpair\tratio\tneed");
  failures.forEach(f => console.log(f));
  console.log(`${failures.length} failure(s)`);
  process.exit(1);
}
const head = ["theme", "band", "scheme", "ground L*", "min text", "min UI", "button edge"];
const w = head.map((h, i) => Math.max(h.length, ...rows.map(r => r[i].length)));
const fmt = r => r.map((v, i) => v.padEnd(w[i])).join("  ");
console.log(fmt(head));
console.log(w.map(n => "-".repeat(n)).join("  "));
rows.forEach(r => console.log(fmt(r)));
console.log(`\n${rows.length} themes, 0 failures`);
