export function h(tag, props = {}, ...children) {
    const [name, ...classes] = tag.split(".");
    const node = document.createElement(name || "div");
    classes.length && node.classList.add(...classes);
    Object.entries(props ?? {}).forEach(([key, value]) => {
        if (value === undefined || value === null || value === false) return;
        if (key.startsWith("on")) node.addEventListener(key.slice(2).toLowerCase(), value);
        else if (key === "style" && typeof value === "object") Object.assign(node.style, value);
        else if (key === "dataset") Object.assign(node.dataset, value);
        else if (key in node && key !== "list" && key !== "translate") node[key] = value;
        else node.setAttribute(key, value === true ? "" : value);
    });
    node.append(...children.flat().filter((c) => c !== null && c !== undefined && c !== false));
    return node;
}

const identity = (el) =>
    [
        el.tagName,
        el.getAttribute("role"),
        el.getAttribute("aria-label") ?? el.title,
        el.textContent.trim().slice(0, 80),
    ].join("|");

export function keeping(root, change) {
    const active = root.contains(document.activeElement) ? document.activeElement : null;
    const key = active && identity(active);
    change();
    if (!key || root.contains(document.activeElement)) return;
    [...root.querySelectorAll(active.tagName)].find((el) => identity(el) === key)?.focus();
}

export function icon(name) {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.classList.add("icon");
    const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
    use.setAttribute("href", `#i-${name}`);
    svg.append(use);
    return svg;
}
