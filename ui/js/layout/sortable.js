let dragging = null;

function slot(container, items, y, x, axis) {
    const position = axis === "x" ? x : y;
    const index = items.findIndex((item) => {
        const box = item.getBoundingClientRect();
        return position < (axis === "x" ? box.left + box.width / 2 : box.top + box.height / 2);
    });
    return index === -1 ? items.length : index;
}

function marker(container, items, index, axis) {
    container.querySelector(":scope > .drop-marker")?.remove();
    const line = document.createElement("div");
    line.className = `drop-marker ${axis}`;
    const anchor = items[index];
    anchor ? container.insertBefore(line, anchor) : container.append(line);
}

export function clear() {
    document.querySelectorAll(".drop-marker").forEach((m) => m.remove());
    document
        .querySelectorAll(".drop-accept, .drop-reject")
        .forEach((n) => n.classList.remove("drop-accept", "drop-reject"));
    document.body.classList.remove("dragging");
    document.body.removeAttribute("data-dragging");
}

const pressed = (event) => [event.altKey && "Alt", event.shiftKey && "Shift", event.key].filter(Boolean).join("+");

export function movable(node, moves, refocus) {
    node.setAttribute("aria-keyshortcuts", [...moves.keys()].join(" "));
    node.addEventListener("keydown", (event) => {
        const move = moves.get(pressed(event));
        if (!move) return;
        event.preventDefault();
        event.stopPropagation();
        move();
        requestAnimationFrame(() => refocus()?.focus());
    });
}

export function draggable(node, group, id, handle = node, effect = "move") {
    handle.draggable = true;
    handle.addEventListener("dragstart", (event) => {
        dragging = { group, id };
        event.dataTransfer.effectAllowed = effect;
        event.dataTransfer.setData("text/plain", id);
        event.dataTransfer.setDragImage(node, 16, 16);
        requestAnimationFrame(() => {
            document.body.classList.add("dragging");
            document.body.dataset.dragging = group;
            node.classList.add("lifted");
        });
    });
    handle.addEventListener("dragend", () => {
        dragging = null;
        node.classList.remove("lifted");
        clear();
    });
}

export function droppable(container, group, selector, axis, onDrop) {
    const items = () =>
        [...container.querySelectorAll(`:scope > ${selector}`)].filter((i) => !i.classList.contains("lifted"));
    container.addEventListener("dragover", (event) => {
        if (dragging?.group !== group) return;
        event.preventDefault();
        marker(container, items(), slot(container, items(), event.clientY, event.clientX, axis), axis);
    });
    container.addEventListener("dragleave", (event) => {
        if (!container.contains(event.relatedTarget)) container.querySelector(":scope > .drop-marker")?.remove();
    });
    container.addEventListener("drop", (event) => {
        if (dragging?.group !== group) return;
        event.preventDefault();
        const at = slot(container, items(), event.clientY, event.clientX, axis);
        const id = dragging.id;
        clear();
        onDrop(id, at);
    });
}

export function accepting(node, group, accepts, onDrop) {
    const mark = (state) => {
        node.classList.toggle("drop-accept", state === true);
        node.classList.toggle("drop-reject", state === false);
    };
    node.addEventListener("dragover", (event) => {
        if (dragging?.group !== group) return;
        const ok = accepts(dragging.id);
        mark(ok);
        if (!ok) return;
        event.preventDefault();
        event.dataTransfer.dropEffect = "copy";
    });
    node.addEventListener("dragleave", (event) => node.contains(event.relatedTarget) || mark(null));
    node.addEventListener("drop", (event) => {
        if (dragging?.group !== group) return;
        event.preventDefault();
        const id = dragging.id;
        clear();
        onDrop(id);
    });
}
