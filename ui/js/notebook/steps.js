import { h, icon } from "../core/dom.js";
import { call } from "../core/ipc.js";
import { count } from "../core/format.js";
import { store } from "../core/store.js";
import { actions } from "../commands/actions.js";
import { notebooks } from "../commands/notebooks.js";
import { toasts } from "../views/toast.js";
import { bridge, variableFor } from "./bridge.js";

const NAME = /^[A-Za-z_][A-Za-z0-9_]*$/;
const facts = (cell) => cell?.metadata?.sera ?? {};
const tagged = (cell, name) => facts(cell).step === name;
const range = (indices) =>
    indices.length === 1 ? `cell ${indices[0] + 1}` : `cells ${indices[0] + 1}–${indices.at(-1) + 1}`;

export const stepOf = (cell) => facts(cell).step ?? null;

class Steps {
    get all() {
        return store.notebook?.notebook.metadata?.sera?.steps ?? [];
    }

    cells(name) {
        return notebooks.cells.flatMap((cell, index) => (tagged(cell, name) ? [index] : []));
    }

    find(name) {
        return this.all.find((step) => step.name === name) ?? null;
    }

    dataset(step) {
        return (
            store.datasets.find(
                (d) => d.path === step.input.path && (d.section ?? null) === (step.input.section ?? null),
            ) ?? null
        );
    }

    reads(indices) {
        const written = new Set();
        return indices.flatMap((index) => {
            const { reads = [], writes = [] } = facts(notebooks.cells[index]);
            const fresh = reads.filter((name) => !written.has(name));
            writes.forEach((name) => written.add(name));
            return fresh;
        });
    }

    writes(indices) {
        return [...new Set(indices.flatMap((index) => facts(notebooks.cells[index]).writes ?? []))];
    }

    save(step, indices) {
        const cells = notebooks.cells.map((cell, index) => {
            const sera = { ...facts(cell) };
            indices.includes(index) ? (sera.step = step.name) : sera.step === step.name && delete sera.step;
            const metadata = { ...cell.metadata, sera };
            Object.keys(sera).length || delete metadata.sera;
            return { ...cell, metadata };
        });
        notebooks.publish(cells);
        notebooks.annotate({ steps: [...this.all.filter((s) => s.name !== step.name), step] });
    }

    remove(name) {
        const cells = notebooks.cells.map((cell) => {
            if (!tagged(cell, name)) return cell;
            const sera = { ...facts(cell) };
            delete sera.step;
            return { ...cell, metadata: { ...cell.metadata, sera } };
        });
        notebooks.publish(cells);
        notebooks.annotate({ steps: this.all.filter((s) => s.name !== name) });
        toasts.show(`${name} is plain cells again`);
    }

    async run(name) {
        const step = this.find(name);
        const indices = this.cells(name);
        const notebook = store.notebook;
        const dataset = this.dataset(step) ?? (await this.open(step));
        const started = performance.now();
        const sent = await call("notebooks.send", {
            path: notebook.path,
            id: dataset.id,
            name: step.input.variable,
            library: step.input.library ?? "",
            raw: false,
        });
        notebooks.kernel(sent.kernel);
        if (!(await notebooks.runAll(indices))) throw new Error(`${name} stopped at a failing cell`);
        await bridge.publish(notebook.path, [step.output]);
        const made = store.datasets.find((d) => d.producer?.path === notebook.path && d.name === step.output);
        const elapsed = Math.round(performance.now() - started);
        toasts.show(
            made
                ? `${name}: ${count(sent.rows)} rows in, ${count(made.rows)} rows out as ${step.output} · ${elapsed} ms`
                : `${name} ran, but ${step.output} is not a data frame`,
        );
        return made;
    }

    async open(step) {
        const opened = await call("datasets.open", { path: step.input.path, section: step.input.section ?? undefined });
        await actions.refresh();
        return store.datasets.find((d) => d.id === opened.id);
    }

    script(name) {
        const step = this.find(name);
        const blocks = this.cells(name).map((index) => {
            const cell = notebooks.cells[index];
            const source = notebooks.source(cell).trim();
            return `# Cell ${index + 1}\n${source}`;
        });
        return [
            `# ${step.input.variable} comes from the app\n${step.input.variable} = df`,
            ...blocks,
            `# ${step.output} goes back to the app\ndf = ${step.output}`,
        ]
            .join("\n\n")
            .concat("\n");
    }

    async visualize(name) {
        const step = this.find(name);
        const dataset = this.dataset(step) ?? (await this.open(step));
        await actions.activate(dataset.id);
        await actions.flow.open(this.script(name), { name, key: `${store.notebook.path}#${name}` });
    }

    strip() {
        const steps = this.all;
        if (!steps.length) return null;
        return h(
            "div.notebook-steps",
            { "aria-label": "Pipeline steps" },
            ...steps.map((step) => {
                const indices = this.cells(step.name);
                return h(
                    "div.notebook-step",
                    { dataset: { step: step.name } },
                    h("span.step-glyph", {}, icon("pulse")),
                    h("strong.step-name", {}, step.name),
                    h("span.step-range", {}, indices.length ? range(indices) : "no cells"),
                    h(
                        "span.step-flow",
                        {},
                        h("code", {}, step.input.variable),
                        " ← ",
                        step.input.name,
                        "  →  ",
                        h("code", {}, step.output),
                    ),
                    h(
                        "span.step-actions",
                        {},
                        this.action("Run", "play", () => this.run(step.name)),
                        this.action("Visualize", "grid", () => this.visualize(step.name)),
                        this.action("Remove", "x", () => this.remove(step.name)),
                    ),
                );
            }),
        );
    }

    action(title, glyph, run) {
        return h(
            "button.tool",
            {
                type: "button",
                title,
                onclick: () => Promise.resolve(run()).catch((error) => toasts.error(error)),
            },
            icon(glyph),
            title,
        );
    }
}

export const steps = new Steps();

export class StepDialog {
    #indices = [];

    constructor(root) {
        this.root = root;
        const field = (label, input) => [h("label.send-label", {}, label), input];
        this.name = h("input.step-name-input", {
            type: "text",
            spellcheck: false,
            autocomplete: "off",
            "aria-label": "Step name",
            oninput: () => this.check(),
        });
        this.input = h("input.step-input", {
            type: "text",
            spellcheck: false,
            "aria-label": "Input variable",
            oninput: () => this.check(),
        });
        this.dataset = h("select.step-dataset", { "aria-label": "Dataset" });
        this.output = h("input.step-output", {
            type: "text",
            spellcheck: false,
            "aria-label": "Output variable",
            oninput: () => this.check(),
        });
        this.problem = h("span.send-problem", { role: "alert" });
        this.summary = h("p.send-target");
        this.button = h("button.tool.primary", { type: "button", onclick: () => this.submit() }, "Make the step");
        this.dialog = h(
            "form.dialog.send.step",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Pipeline step from cells",
                onsubmit: (event) => {
                    event.preventDefault();
                    this.submit();
                },
                onkeydown: (event) => event.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Pipeline step from cells"),
            h(
                "p.dialog-text",
                {},
                "The cells become one step: it takes a dataset of the app as a variable, runs the cells in order ",
                "and gives back a data frame as a live dataset.",
            ),
            h(
                "div.send-grid",
                {},
                ...field("Name", this.name),
                ...field("Takes", this.input),
                ...field("From", this.dataset),
                ...field("Gives", this.output),
            ),
            this.problem,
            this.summary,
            h(
                "div.dialog-actions",
                {},
                h("button.tool", { type: "button", onclick: () => this.close() }, "Cancel"),
                this.button,
            ),
        );
        this.root.append(this.dialog);
    }

    open() {
        if (!store.notebook) return toasts.show("Open a notebook first");
        if (!store.datasets.length) return toasts.show("Open a dataset first: the step reads one");
        const chosen = notebooks.chosen.filter((index) => notebooks.cells[index]?.cell_type === "code");
        this.#indices = chosen.length > 1 ? chosen : [store.cell];
        const reads = steps.reads(this.#indices);
        const writes = steps.writes(this.#indices);
        const linked = bridge.links.find(([bind]) => reads.includes(bind.variable))?.[0];
        const source = linked
            ? store.datasets.find((d) => d.path === linked.source && !d.producer)
            : (store.dataset ?? store.datasets.find((d) => !d.producer));
        this.input.value = linked?.variable ?? reads[0] ?? variableFor(source);
        this.output.value = writes.at(-1) ?? "result";
        this.name.value = `step_${steps.all.length + 1}`;
        this.dataset.replaceChildren(
            ...store.datasets
                .filter((d) => !d.producer)
                .map((d) => h("option", { value: String(d.id), selected: d.id === source?.id }, d.name)),
        );
        this.summary.replaceChildren(icon("pulse"), h("span", {}, `${range(this.#indices)} of ${store.notebook.name}`));
        this.root.hidden = false;
        this.check();
        this.name.focus();
        this.name.select();
    }

    close() {
        this.root.hidden = true;
    }

    check() {
        const names = [this.name, this.input, this.output].map((input) => input.value.trim());
        const problem = names.some((name) => !NAME.test(name))
            ? "Names take letters, digits and _, not starting with a digit"
            : steps.find(names[0]) && !this.#indices.every((index) => stepOf(notebooks.cells[index]) === names[0])
              ? "Replaces the step of the same name"
              : "";
        this.problem.textContent = problem;
        this.problem.classList.toggle("bad", problem.startsWith("Names"));
        this.button.disabled = problem.startsWith("Names");
        return !this.button.disabled;
    }

    submit() {
        if (!this.check()) return;
        const dataset = store.datasets.find((d) => String(d.id) === this.dataset.value);
        if (!dataset) return;
        const linked = bridge.links.find(([bind]) => bind.variable === this.input.value.trim())?.[0];
        const step = {
            name: this.name.value.trim(),
            input: {
                variable: this.input.value.trim(),
                path: dataset.path,
                section: dataset.section ?? null,
                name: dataset.name,
                library: linked?.library ?? "pandas",
            },
            output: this.output.value.trim(),
        };
        steps.save(step, this.#indices);
        this.close();
        toasts.show(`${step.name} is a pipeline step: ${range(this.#indices)}`);
    }
}
