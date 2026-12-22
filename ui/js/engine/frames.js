import { h } from "../core/dom.js";
import { decorate } from "./methods.js";
import { Theme } from "./themes.js";

export const token = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

export function framed(title, html, tones = ["--chart-focus"]) {
    const background = token("--raised");
    const style = new Theme({ values: { palette: tones.map(token), background } }).calls();
    const frame = h("iframe", { title, sandbox: "allow-scripts" });
    frame.srcdoc = `<style>html,body{margin:0;height:100%;overflow:hidden;background:${background}}</style>${decorate(html, style)}`;
    return frame;
}
