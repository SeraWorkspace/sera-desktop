import { h, icon } from "../core/dom.js";
import { bytes } from "../core/format.js";
import { markdown } from "../core/markdown.js";
import { store } from "../core/store.js";
import { updates } from "../commands/updates.js";
import { toasts } from "./toast.js";

const when = (time) =>
    time
        ? new Date(time).toLocaleString([], { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })
        : "never";
const published = (time) => (time ? new Date(time).toLocaleDateString([], { dateStyle: "medium" }) : "");
const percent = (status) => (status.total ? Math.floor((100 * (status.received ?? 0)) / status.total) : 0);

const action = (label, run, primary = false) =>
    h(
        `button.tool${primary ? ".primary" : ""}`,
        { type: "button", onclick: () => Promise.resolve(run()).catch((error) => toasts.error(error)) },
        label,
    );

class Stage {
    constructor(id, tone) {
        this.id = id;
        this.tone = tone;
    }

    headline(status) {
        return `Sera Desktop ${status.current}`;
    }

    detail() {
        return "";
    }

    body() {
        return [];
    }

    actions() {
        return [action("Check now", () => updates.check(), true)];
    }
}

class UnknownStage extends Stage {
    detail() {
        return "Updates have not been checked since the app started.";
    }
}

class LatestStage extends Stage {
    headline(status) {
        return `Sera Desktop ${status.current} is up to date`;
    }

    detail(status) {
        return status.prerelease ? "No newer version, pre-releases included." : "No newer stable version.";
    }
}

class ReleaseStage extends Stage {
    headline(status) {
        return `Sera Desktop ${status.release.version}`;
    }

    detail(status) {
        const release = status.release;
        const asset = release.asset;
        return [
            release.prerelease ? "Pre-release" : "Release",
            published(release.published),
            asset ? `${asset.name} · ${bytes(asset.size)}` : "No installer for this computer",
        ]
            .filter(Boolean)
            .join(" · ");
    }

    body(status) {
        const notes = h("div.update-notes.markdown", { translate: status.release.notes ? "no" : null });
        notes.innerHTML = markdown(status.release.notes || "No release notes.");
        return [notes];
    }

    page() {
        return action("Release page", () => updates.page());
    }
}

class AvailableStage extends ReleaseStage {
    actions(status) {
        const usable = status.release.asset && status.supported;
        return [this.page(), usable ? action("Download", () => updates.download(), true) : null];
    }
}

class DownloadingStage extends ReleaseStage {
    body(status) {
        const asset = status.release.asset;
        return [
            h(
                "div.update-progress",
                { role: "status", "aria-live": "polite" },
                h("progress", { max: 100, value: percent(status), "aria-label": "Download" }),
                h(
                    "span",
                    {},
                    `${bytes(status.received ?? 0)} of ${bytes(status.total ?? asset.size)} · ${percent(status)}%`,
                ),
            ),
            ...super.body(status),
        ];
    }

    actions() {
        return [action("Cancel", () => updates.cancel())];
    }
}

class ReadyStage extends ReleaseStage {
    detail(status) {
        return `Downloaded and checked. ${status.how ?? ""}`;
    }

    actions() {
        return [this.page(), action("Restart now", () => updates.install(), true)];
    }
}

class FailedStage extends Stage {
    detail(status) {
        return status.message;
    }

    actions(status) {
        return status.release
            ? [action("Try again", () => updates.download(), true)]
            : [action("Check again", () => updates.check(), true)];
    }
}

const STAGES = new Map(
    [
        new UnknownStage("unknown", "idle"),
        new LatestStage("latest", "ok"),
        new AvailableStage("available", "new"),
        new DownloadingStage("downloading", "new"),
        new ReadyStage("ready", "ok"),
        new FailedStage("failed", "bad"),
    ].map((stage) => [stage.id, stage]),
);

const CHOICES = [
    ["automatic", "Check for updates when the app starts"],
    ["prerelease", "Include pre-releases"],
];

export class UpdatesDialog {
    constructor(root) {
        this.root = root;
        this.badge = h("span.update-badge");
        this.headline = h("strong.update-headline");
        this.detail = h("span.update-detail");
        this.body = h("div.update-body");
        this.choices = h("div.update-choices");
        this.checked = h("span.update-checked");
        this.actions = h("div.dialog-actions");
        this.dialog = h(
            "div.dialog.updates",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Updates",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Updates"),
            h("header.update-head", {}, this.badge, h("div.update-names", {}, this.headline, this.detail)),
            this.body,
            h("footer.update-foot", {}, this.choices, this.checked),
            this.actions,
        );
        this.root.append(this.dialog);
        store.on("update", () => this.root.hidden || this.paint());
    }

    async open() {
        this.root.hidden = false;
        const status = await updates.status();
        status.stage === "unknown" && (await updates.check().catch((error) => toasts.error(error)));
        this.paint();
        this.actions.querySelector(".primary, button")?.focus();
    }

    close() {
        this.root.hidden = true;
    }

    paint() {
        const status = store.update;
        if (!status) return;
        const stage = STAGES.get(status.stage) ?? STAGES.get("unknown");
        this.badge.className = `update-badge ${stage.tone}`;
        this.badge.replaceChildren(icon(stage.tone === "bad" ? "alert" : "download"));
        this.headline.textContent = stage.headline(status);
        this.detail.textContent = stage.detail(status);
        this.body.replaceChildren(...stage.body(status));
        this.body.hidden = !this.body.childElementCount;
        this.choices.replaceChildren(
            ...CHOICES.map(([key, label]) =>
                h(
                    "label.update-choice",
                    {},
                    h("input", {
                        type: "checkbox",
                        checked: Boolean(status[key]),
                        onchange: (event) =>
                            updates.choose({ [key]: event.target.checked }).catch((error) => toasts.error(error)),
                    }),
                    label,
                ),
            ),
        );
        this.checked.textContent = `Last checked ${when(status.checked)} · running ${status.current}`;
        this.actions.replaceChildren(
            action("Close", () => this.close()),
            ...stage.actions(status).filter(Boolean),
        );
    }
}
