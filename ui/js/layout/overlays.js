const OVERLAY = ".palette-backdrop";
const FOCUSABLE = "input:not([type=hidden]), select, textarea, button:not(:disabled), [tabindex]";

class Overlays {
    top() {
        return [...document.querySelectorAll(`${OVERLAY}:not([hidden])`)].at(-1) ?? null;
    }

    dialog(overlay) {
        return overlay.querySelector("[role=dialog]") ?? overlay.firstElementChild;
    }

    focus(overlay) {
        if (overlay.hidden || overlay.contains(document.activeElement)) return;
        const dialog = this.dialog(overlay);
        (dialog?.querySelector(FOCUSABLE) ?? dialog)?.focus?.({ preventScroll: true });
    }

    dismiss(event) {
        const overlay = this.top();
        if (event.key !== "Escape" || event.defaultPrevented || !overlay || overlay.contains(event.target)) return;
        this.dialog(overlay)?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    }

    watch(target = window) {
        target.addEventListener("keydown", (event) => this.dismiss(event));
        const observer = new MutationObserver((changes) =>
            changes.forEach(({ target: overlay }) => requestAnimationFrame(() => this.focus(overlay))),
        );
        document
            .querySelectorAll(OVERLAY)
            .forEach((overlay) => observer.observe(overlay, { attributes: true, attributeFilter: ["hidden"] }));
    }
}

export const overlays = new Overlays();
