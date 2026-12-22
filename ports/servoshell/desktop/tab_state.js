// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Runs in the top-level page, never in the privileged chrome. Keep capture
// and restore eligibility identical. Do not submit forms or synthesize input.
(function(expected, saved) {
    "use strict";
    if (this.location.href !== expected) return null;
    const page = this.document;
    const fields = [];
    let editor;
    let budget = 16384;
    const collecting = saved === null;
    const controls = page.querySelectorAll("input, textarea");
    const hasPassword = page.querySelector('input[type="password" i]');
    const sensitive = /pass(word|code)?|pin|secret|token|card|ccnum|cvc|cvv|otp|one.time|verification|security|social.security|ssn|auth|credit|debit/i;
    // Read the words labelling the control, excluding its contents. A
    // textarea's text node is its initial value, even after the user edits it.
    function labelText(control) {
        const label = control.labels?.[0];
        if (!label) return "";
        if (control.type !== "textarea" || !label.contains(control)) return label.textContent.trim();
        const walker = page.createTreeWalker(label, NodeFilter.SHOW_TEXT);
        let text = "";
        for (let node = walker.nextNode(); node; node = walker.nextNode()) {
            if (!control.contains(node)) text += node.data;
        }
        return text.trim();
    }

    // Some forms put the only editor immediately after a short prompt.
    // Treat that prompt as part of the identity, never as a general search
    // for nearby text. A second control makes the association ambiguous.
    function precedingPrompt(control) {
        if (controls.length !== 1) return "";
        const prompt = control.previousElementSibling;
        if (!prompt || !prompt.matches("p, label:not([for])") || prompt.childElementCount ||
            prompt.isContentEditable || prompt.closest("[inert], [hidden]") ||
            !prompt.getClientRects().length || getComputedStyle(prompt).visibility !== "visible") return "";
        for (let node = control.previousSibling; node !== prompt; node = node.previousSibling) {
            if (node.nodeType === Node.TEXT_NODE && node.data.trim()) return "";
        }
        const text = prompt.textContent.trim();
        return text.length <= 160 ? text : "";
    }

    // In an unlabelled checklist the row may be the only stable identifier.
    // Never rely on the ordinal alone or guess between identical entries.
    // Limit discovery to small forms and one control per row.
    let rows;
    function checklistKey(control) {
        if (controls.length > 256) return "";
        if (!rows) {
            rows = new Map();
            const seen = new Map();
            for (const item of controls) {
                if (item.type !== "checkbox") continue;
                const row = item.closest("tr,li");
                if (!row || row.querySelectorAll("input, textarea, select, button").length !== 1) continue;
                const words = row.textContent.trim();
                if (!words || words.length > 480) continue;
                const key = row.localName === "tr" ?
                    "tr:" + JSON.stringify(Array.from(row.cells, cell => cell.textContent.trim())) :
                    "li:" + words;
                if (seen.has(key)) {
                    rows.delete(seen.get(key));
                    continue;
                }
                rows.set(item, key);
                seen.set(key, item);
            }
        }
        return rows.get(control) || "";
    }
    for (let i = 0; !hasPassword && i < Math.min(controls.length, 256); i++) {
        const el = controls[i];
        const checkbox = el.type === "checkbox";
        if (!["text", "search", "textarea", "checkbox"].includes(el.type) || el.readOnly || el.matches(":disabled") ||
            !el.getClientRects().length || el.closest("[inert], [hidden]") ||
            this.getComputedStyle(el).visibility !== "visible") continue;
        if ([el, el.form].some(owner => {
            const setting = owner?.getAttribute("autocomplete")?.trim().toLowerCase();
            return setting && setting !== "on";
        })) continue;
        const label = labelText(el);
        const identity = [i, el.type, el.id, el.name, el.placeholder, label,
            el.getAttribute("aria-label") || "", el.form?.id || "", el.form?.action || ""];
        // Index and type alone cannot distinguish two anonymous prefilled
        // inputs. Require a stable identifier, including a wrapping label.
        const identified = label || el.id || el.name || identity[6];
        if (!identified && checkbox) {
            const key = checklistKey(el);
            if (!key) continue;
            identity.push(key);
        } else if (!identified && el.type !== "textarea" && el.defaultValue) {
            const prompt = precedingPrompt(el);
            if (!prompt) continue;
            identity.push(prompt);
        }
        if (checkbox) {
            if (el.indeterminate) continue;
            identity.push(el.defaultChecked, el.value);
        }
        if (identity.some(part => String(part).length > 512 || sensitive.test(part))) continue;
        if (checkbox) {
            // Save only changed choices. Never replace a choice made by the
            // new document, or copy it to a control with a different default.
            if (collecting) {
                if (el.checked !== el.defaultChecked && fields.length < 32) fields.push({identity, checked: el.checked});
            } else if (el.checked === el.defaultChecked) {
                const match = saved.fields.find(f => f.identity.length === identity.length &&
                    identity.every((part, index) => f.identity[index] === part));
                if (typeof match?.checked === "boolean") el.checked = match.checked;
            }
            continue;
        }
        // An edit to a prefilled note (including deleting it) belongs only
        // to that version of the note. Keep both strings within the budget.
        // A single-line control strips line breaks from its live value.
        const initial = el.type === "textarea" ? el.defaultValue.replace(/\r\n?/g, "\n") :
            el.defaultValue.replace(/[\r\n]/g, "");
        if (collecting) {
            const value = el.value;
            const cost = initial.length + value.length;
            if (value === initial || cost > budget || fields.length === 32) continue;
            const field = {identity, initial, value};
            if (el === page.activeElement) {
                field.selection = [el.selectionStart, el.selectionEnd, el.selectionDirection];
            }
            fields.push(field);
            budget -= cost;
        } else if (el.value === initial) {
            const match = saved.fields.find(f => f.identity.length === identity.length &&
                identity.every((part, index) => f.identity[index] === part));
            if (match && match.initial === initial && typeof match.value === "string") {
                el.value = match.value;
                if (Array.isArray(match.selection)) editor = {el, match};
            }
        }
    }
    // The next Tab should continue from a keyboard-focused link, even when
    // the old page was closed far below the fold. Do not focus a replacement
    // link or run an activation. The tab snapshot is short-lived and local.
    function linkIdentity(el) {
        if (hasPassword || !el?.matches("a[href]") || el.tabIndex < 0 || el.isContentEditable ||
            el.closest("[inert], [hidden]") || !el.getClientRects().length ||
            getComputedStyle(el).visibility !== "visible" ||
            !["http:", "https:", "file:"].includes(el.protocol) || el.username || el.password ||
            el.href.length > 2048 || el.id.length > 256) return null;
        const index = Array.prototype.indexOf.call(page.links, el);
        return index < 0 ? null : {index, id: el.id, href: el.href};
    }
    if (collecting) {
        const active = page.activeElement;
        const link = active?.matches("a:focus-visible") ? linkIdentity(active) : null;
        if (!link && !fields.length && !this.scrollX && !this.scrollY) return null;
        return JSON.stringify({fields, link, x: this.scrollX, y: this.scrollY});
    }
    // Keep a new focus choice or an edited value. Reopening in the
    // background should never take the keyboard away from another tab.
    if (editor && page.visibilityState === "visible" && page.activeElement === page.body) {
        const {el, match} = editor;
        const [start, end, direction] = match.selection;
        if (el.isConnected && el.value === match.value && Number.isInteger(start) &&
            Number.isInteger(end) && start >= 0 && start <= end && end <= el.value.length) {
            el.focus({preventScroll: true});
            if (page.activeElement === el && el.value === match.value) {
                el.setSelectionRange(start, end, direction);
            }
        }
    }
    if (!editor && saved.link && page.visibilityState === "visible" &&
        page.activeElement === page.body && this.history.scrollRestoration !== "manual" &&
        !this.scrollX && !this.scrollY && Number.isInteger(saved.link.index)) {
        const target = page.links[saved.link.index];
        const current = linkIdentity(target);
        if (current && current.id === saved.link.id && current.href === saved.link.href) {
            target.focus({preventScroll: true});
        }
    }
    if (this.history.scrollRestoration !== "manual" && !this.scrollX && !this.scrollY) {
        this.scrollTo(saved.x, saved.y);
    }
})
