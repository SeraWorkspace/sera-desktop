import { store } from "../core/store.js";

export class View {
    constructor(root, topics = []) {
        this.root = root;
        topics.forEach((topic) => store.on(topic, () => this.render()));
    }

    mount() {
        this.render();
        return this;
    }

    render() {}

    fill(...children) {
        this.root.replaceChildren(...children.flat().filter(Boolean));
    }
}
