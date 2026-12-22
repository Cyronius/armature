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
        const label = el.labels?.[0]?.textContent?.trim() || "";
        const identity = [i, el.type, el.id, el.name, el.placeholder, label,
            el.getAttribute("aria-label") || "", el.form?.id || "", el.form?.action || ""];
        // Index and type alone cannot distinguish two anonymous prefilled
        // inputs. Require a stable identifier, including a wrapping label.
        const identified = label || el.id || el.name || identity[6];
        if (!identified && (checkbox || (el.type !== "textarea" && el.defaultValue))) continue;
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
                const match = saved.fields.find(f => identity.every((part, index) => f.identity[index] === part));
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
            const match = saved.fields.find(f => identity.every((part, index) => f.identity[index] === part));
            if (match && match.initial === initial && typeof match.value === "string") {
                el.value = match.value;
                if (Array.isArray(match.selection)) editor = {el, match};
            }
        }
    }
    if (collecting) {
        if (!fields.length && !this.scrollX && !this.scrollY) return null;
        return JSON.stringify({fields, x: this.scrollX, y: this.scrollY});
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
    if (this.history.scrollRestoration !== "manual" && !this.scrollX && !this.scrollY) {
        this.scrollTo(saved.x, saved.y);
    }
})
