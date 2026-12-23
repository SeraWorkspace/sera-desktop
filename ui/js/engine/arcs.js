const PATH = /(<path\b[^>]*?\sd=")([^"]*\bA[^"]*)"/g;
const STEP = /([MLAZ])([^A-Za-z]*)/g;
const DRAWN = /^\s*(?:[MLAZ][\d\s.,eE+-]*)+$/;
const NEAR = 0.01;
const SNUG = 1;

const numbers = (text) =>
    text
        .trim()
        .split(/[\s,]+/)
        .filter(Boolean)
        .map(Number);
const point = (values) => values.slice(-2);
const apart = ([ax, ay], [bx, by]) => Math.hypot(ax - bx, ay - by);
const fixed = (values) => values.map((value) => Number(value.toFixed(2)));

export class Step {
    constructor(command, values) {
        this.command = command;
        this.values = values;
    }

    get end() {
        return point(this.values);
    }

    turns(from) {
        return this.command === "A" && this.values[3] === 1 && from && apart(from, this.end) < NEAR;
    }

    text() {
        const values = fixed(this.values);
        return this.command === "A"
            ? `A${values[0]},${values[1]} ${values[2]} ${values[3]},${values[4]} ${values[5]},${values[6]}`
            : `${this.command}${values.length ? values.join(",") : ""}`;
    }
}

export class Arcs {
    steps(d) {
        return [...d.matchAll(STEP)].map(([, command, rest]) => new Step(command, numbers(rest)));
    }

    corners(steps) {
        return steps.flatMap((step, at) => {
            if (step.command !== "M" && step.command !== "L") return [];
            const next = steps[at + 1];
            return [{ at: step.end, radius: next?.turns(step.end) ? next.values[0] : 0 }];
        });
    }

    centre(steps) {
        const [first, second] = this.corners(steps);
        if (!second || first.radius === second.radius) return null;
        const share = first.radius / (first.radius - second.radius);
        return first.at.map((value, axis) => value + (second.at[axis] - value) * share);
    }

    mend(d) {
        if (!DRAWN.test(d)) return d;
        const steps = this.steps(d);
        let from = null;
        const full = steps.map((step) => {
            const turned = step.turns(from);
            step.command === "Z" || (from = step.end);
            return turned;
        });
        if (!full.some(Boolean)) return d;
        const centre = this.centre(steps);
        if (!centre) return d;
        const rings = steps.map((step, at) => full[at] && Math.abs(apart(step.end, centre) - step.values[0]) < SNUG);
        if (!rings.some(Boolean)) return d;
        return steps
            .flatMap((step, at) => {
                if (step.command === "L" && (rings[at - 1] || rings[at + 1]))
                    return [...(rings[at - 1] ? [new Step("Z", [])] : []), new Step("M", step.values)];
                if (!rings[at]) return [step];
                const [rx, ry, turn, , sweep] = step.values;
                const across = step.end.map((value, axis) => 2 * centre[axis] - value);
                return [
                    new Step("A", [rx, ry, turn, 0, sweep, ...across]),
                    new Step("A", [rx, ry, turn, 0, sweep, ...step.end]),
                ];
            })
            .map((step) => step.text())
            .join(" ");
    }

    apply(html) {
        if (typeof html !== "string" || !html.includes("<path")) return html;
        return html.replace(PATH, (whole, head, d) => `${head}${this.mend(d)}"`);
    }
}

export const arcs = new Arcs();
