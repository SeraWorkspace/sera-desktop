export const SIZE = { width: 212, height: 78 };
const GAP = { layer: 56, row: 22, band: 48, pad: 18, head: 30 };
const WRAP = { LR: 4200, TB: 2400 };
const INPUTS = "inputs";
const SOURCE = "in:";
const GROUP = "group:";
const DETAILS = new Map([
    ["steps", new Set(["column", "operator", "item"])],
    ["all", new Set()],
]);

export const details = [...DETAILS.keys()];

const total = (values) => values.reduce((sum, value) => sum + (value ?? 0), 0);

class Node {
    constructor(raw, band, group) {
        Object.assign(this, raw);
        this.id = raw.id ?? raw.node;
        this.inputs = raw.inputs ?? [];
        this.band = band;
        this.group = group;
    }

    get source() {
        return this.id.startsWith(SOURCE);
    }

    get table() {
        return this.output?.columns ? this.output : null;
    }
}

class Planned {
    constructor(plan) {
        this.sites = plan.sites ?? [];
        this.statements = plan.statements ?? [];
        this.inner = new Set(this.sites.flatMap((site) => site.children ?? []));
    }

    nodes() {
        const writer = new Map();
        const opaque = new Set();
        const sources = new Map();
        const nodes = this.sites.map((site) => ({ ...site, node: site.id, inputs: [...(site.children ?? [])] }));
        const byId = new Map(nodes.map((node) => [node.node, node]));
        this.statements.forEach((statement) => {
            const sites = statement.sites ?? [];
            sites.forEach((id) => {
                const node = byId.get(id);
                if (!node || node.function) return;
                (node.names ?? []).forEach((name) => {
                    if (opaque.has(name)) return;
                    if (writer.has(name)) return node.inputs.push(writer.get(name));
                    sources.has(name) ||
                        sources.set(name, { node: `${SOURCE}${name}`, role: "source", kind: "source", label: name });
                    node.inputs.push(`${SOURCE}${name}`);
                });
            });
            const roots = sites.filter((id) => !this.inner.has(id) && !byId.get(id)?.function);
            statement.writes.forEach((name) =>
                statement.role === "step" && roots.length
                    ? writer.set(name, roots[roots.length - 1])
                    : statement.role !== "step" && opaque.add(name),
            );
        });
        return [...sources.values(), ...nodes];
    }
}

export class Graph {
    constructor(found, view) {
        const plan = found.plan ?? {};
        this.sections = plan.sections ?? [];
        this.statements = plan.statements ?? [];
        this.kinds = new Map((found.kinds ?? []).map((kind) => [kind.id, kind]));
        this.live = Boolean(found.nodes?.length);
        const raw = this.live ? found.nodes : new Planned(plan).nodes();
        this.all = raw.map((node) => this.adopt(node));
        this.byId = new Map(this.all.map((node) => [node.id, node]));
        this.flags = new Map();
        (found.findings ?? []).forEach((group) =>
            group.items.forEach((item) => {
                this.flags.has(item.node) || this.flags.set(item.node, []);
                this.flags.get(item.node).push({ ...item, probe: group.probe, title: group.title });
            }),
        );
        this.view = view;
        this.build();
    }

    adopt(raw) {
        const id = raw.id ?? raw.node;
        if (id.startsWith(SOURCE)) return new Node(raw, INPUTS, null);
        const during = raw.during ?? raw.statement;
        const section = this.statements[during]?.section ?? raw.section ?? 0;
        const group = raw.function ? `fn:${raw.file ?? ""}:${raw.function}` : null;
        return new Node(raw, `section:${section}`, group);
    }

    kind(node) {
        return this.kinds.get(node.kind) ?? { id: node.kind ?? "call", label: node.kind ?? "Call", icon: "pointer" };
    }

    title(key) {
        const named = this.view.names?.[key];
        if (named) return named;
        if (key === INPUTS) return "Inputs";
        if (key.startsWith("fn:")) return `${key.split(":").pop()}()`;
        return this.sections[Number(key.split(":")[1])]?.title ?? key;
    }

    hidden(node) {
        if (node.source) return !this.consumed.has(node.id);
        return (DETAILS.get(this.view.detail) ?? new Set()).has(node.role);
    }

    folded(node) {
        const collapsed = this.view.collapsed ?? [];
        if (node.group && collapsed.includes(node.group)) return node.group;
        if (collapsed.includes(node.band) && node.band !== INPUTS) return node.band;
        return null;
    }

    build() {
        this.consumed = new Set(this.all.flatMap((node) => node.inputs));
        const groups = new Map();
        const kept = [];
        this.all.forEach((node) => {
            const folded = this.folded(node);
            if (folded) {
                groups.has(folded) || groups.set(folded, []);
                return groups.get(folded).push(node);
            }
            this.hidden(node) || kept.push(node);
        });
        const stand = new Map();
        groups.forEach((members, key) => stand.set(key, this.summary(key, members)));
        this.nodes = [...kept, ...stand.values()];
        const at = new Map(this.nodes.map((node) => [node.id, node]));
        const delegate = new Map();
        groups.forEach((members, key) => members.forEach((node) => delegate.set(node.id, `${GROUP}${key}`)));
        const resolved = new Map();
        const resolve = (id, trail = new Set()) => {
            if (delegate.has(id)) return [delegate.get(id)];
            if (at.has(id)) return [id];
            if (resolved.has(id)) return resolved.get(id);
            if (trail.has(id)) return [];
            trail.add(id);
            const found = [...new Set((this.byId.get(id)?.inputs ?? []).flatMap((input) => resolve(input, trail)))];
            resolved.set(id, found);
            return found;
        };
        const edges = new Map();
        const link = (from, to, via = false) => {
            if (from === to || !at.has(from) || !at.has(to)) return;
            edges.set(`${from}>${to}`, { from, to, via });
        };
        this.all.forEach((node) => {
            const [target] = resolve(node.id);
            if (!target || (!at.has(node.id) && !delegate.has(node.id))) return;
            node.inputs.forEach((input) => resolve(input).forEach((from) => link(from, target)));
            node.via && resolve(node.via).forEach((from) => link(from, target, true));
        });
        this.edges = [...edges.values()];
        this.into = new Map(this.nodes.map((node) => [node.id, this.edges.filter((edge) => edge.to === node.id)]));
    }

    summary(key, members) {
        const last = [...members].reverse().find((node) => node.table);
        const band = key.startsWith("fn:") ? members[0].band : key;
        return new Node(
            {
                id: `${GROUP}${key}`,
                role: "group",
                kind: "group",
                label: this.title(key),
                members: members.map((node) => node.id),
                calls: total(members.map((node) => node.calls)),
                elapsed: total(members.filter((node) => node.role !== "function").map((node) => node.elapsed)),
                peak: Math.max(0, ...members.map((node) => node.peak ?? 0)),
                output: last?.output,
                error: members.find((node) => node.error)?.error,
                cached: members.every((node) => node.cached),
                inputs: [],
            },
            band,
            null,
        );
    }

    bands() {
        const order = [INPUTS, ...this.sections.map((_, index) => `section:${index}`)];
        this.nodes.forEach((node) => order.includes(node.band) || order.push(node.band));
        return order.filter((band) => this.nodes.some((node) => node.band === band));
    }

    layers(members) {
        const inside = new Set(members.map((node) => node.id));
        const depth = new Map();
        const visit = (id, trail) => {
            if (depth.has(id)) return depth.get(id);
            if (trail.has(id)) return 0;
            trail.add(id);
            const before = (this.into.get(id) ?? []).filter((edge) => inside.has(edge.from));
            const found = before.length ? 1 + Math.max(...before.map((edge) => visit(edge.from, trail))) : 0;
            trail.delete(id);
            depth.set(id, found);
            return found;
        };
        members.forEach((node) => visit(node.id, new Set()));
        return depth;
    }

    layout(direction) {
        const across = direction === "TB";
        const along = across ? SIZE.height : SIZE.width;
        const side = across ? SIZE.width : SIZE.height;
        const place = new Map();
        const frames = [];
        let offset = GAP.pad;
        let lane = 0;
        let widest = 0;
        this.bands().forEach((band) => {
            const members = this.nodes.filter((node) => node.band === band);
            const depth = this.layers(members);
            const count = 1 + Math.max(0, ...depth.values());
            const length = count * along + (count - 1) * GAP.layer + GAP.pad * 2;
            if (offset > GAP.pad && offset + length > WRAP[direction]) {
                offset = GAP.pad;
                lane += widest + GAP.band;
                widest = 0;
            }
            const start = offset + GAP.pad;
            let reach = GAP.head + GAP.pad;
            for (let layer = 0; layer < count; layer += 1) {
                const row = members.filter((node) => depth.get(node.id) === layer);
                const wanted = (node) => {
                    const before = (this.into.get(node.id) ?? []).map((edge) => place.get(edge.from)).filter(Boolean);
                    return before.length ? total(before.map((at) => at.s)) / before.length - lane : null;
                };
                const key = (node) => wanted(node) ?? Number.MAX_SAFE_INTEGER;
                row.sort(
                    (a, b) =>
                        String(a.group ?? "").localeCompare(String(b.group ?? "")) ||
                        key(a) - key(b) ||
                        this.all.indexOf(a) - this.all.indexOf(b),
                );
                let next = GAP.head + GAP.pad;
                row.forEach((node) => {
                    const desired = wanted(node);
                    const s = desired === null ? next : Math.max(next, desired);
                    place.set(node.id, { p: start + layer * (along + GAP.layer), s: lane + s });
                    next = s + side + GAP.row;
                });
                reach = Math.max(reach, next);
            }
            frames.push({ key: band, title: this.title(band), p: offset, s: lane, length, breadth: reach + GAP.pad });
            widest = Math.max(widest, reach + GAP.pad);
            offset += length + GAP.band;
        });
        const flip = ({ p, s }) => (across ? { x: s, y: p } : { x: p, y: s });
        const saved = this.view.positions ?? {};
        const positions = new Map(
            [...place.entries()].map(([id, at]) => [id, saved[id] ? { ...saved[id] } : flip(at)]),
        );
        const boxes = frames.map((frame) => ({
            key: frame.key,
            title: frame.title,
            band: true,
            ...(across
                ? { x: frame.s, y: frame.p, width: frame.breadth, height: frame.length }
                : { x: frame.p, y: frame.s, width: frame.length, height: frame.breadth }),
        }));
        const functions = new Map();
        this.nodes
            .filter((node) => node.group)
            .forEach((node) => {
                functions.has(node.group) || functions.set(node.group, []);
                functions.get(node.group).push(positions.get(node.id));
            });
        functions.forEach((points, key) =>
            boxes.push({ key, title: this.title(key), band: false, ...this.bounds(points, 10) }),
        );
        if (Object.keys(saved).length) {
            boxes
                .filter((box) => box.band)
                .forEach((box) => {
                    const points = this.nodes
                        .filter((node) => node.band === box.key)
                        .map((node) => positions.get(node.id));
                    Object.assign(box, this.bounds(points, GAP.pad, GAP.head));
                });
        }
        return { positions, frames: boxes, bounds: this.bounds([...positions.values()], GAP.pad * 2, GAP.head) };
    }

    bounds(points, pad, head = pad) {
        if (!points.length) return { x: 0, y: 0, width: 0, height: 0 };
        const left = Math.min(...points.map((at) => at.x)) - pad;
        const top = Math.min(...points.map((at) => at.y)) - head - pad;
        const right = Math.max(...points.map((at) => at.x + SIZE.width)) + pad;
        const bottom = Math.max(...points.map((at) => at.y + SIZE.height)) + pad;
        return { x: left, y: top, width: right - left, height: bottom - top };
    }

    upstream(id) {
        const seen = new Set();
        const walk = (at) =>
            (this.into.get(at) ?? []).forEach((edge) => seen.has(edge.from) || (seen.add(edge.from), walk(edge.from)));
        walk(id);
        return seen;
    }

    consumers(id) {
        return this.edges.filter((edge) => edge.from === id).map((edge) => edge.to);
    }

    before(node) {
        return node.inputs.map((id) => this.byId.get(id)).find((input) => input?.table)?.table ?? null;
    }
}
