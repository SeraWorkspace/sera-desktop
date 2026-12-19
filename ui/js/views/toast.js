import { h } from "../core/dom.js";

const LIFETIME = 4200;

class Toasts {
    #root = null;

    attach(root) {
        this.#root = root;
    }

    show(message, tone = "info") {
        const toast = h(`div.toast.${tone}`, { role: "status" }, message);
        this.#root.append(toast);
        requestAnimationFrame(() => toast.classList.add("in"));
        setTimeout(() => {
            toast.classList.remove("in");
            setTimeout(() => toast.remove(), 300);
        }, LIFETIME);
    }

    error(error) {
        this.show(String(error?.message ?? error), "error");
    }
}

export const toasts = new Toasts();
