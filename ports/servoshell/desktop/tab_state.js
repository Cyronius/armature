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
    let budget = 16384;
    const collecting = saved === null;
    const controls = page.querySelectorAll("input, textarea");
    const hasPassword = page.querySelector('input[type="password" i]');
    const sensitive = /pass(word|code)?|pin|secret|token|card|ccnum|cvc|cvv|otp|one.time|verification|security|social.security|ssn|auth|credit|debit/i;
    for (let i = 0; !hasPassword && i < Math.min(controls.length, 256); i++) {
        const el = controls[i];
        if (!["text", "search", "textarea"].includes(el.type) || el.readOnly || el.disabled ||
            el.defaultValue || !el.getClientRects().length || el.closest("[inert], [hidden]")) continue;
        if ([el, el.form].some(owner => {
            const setting = owner?.getAttribute("autocomplete")?.trim().toLowerCase();
            return setting && setting !== "on";
        })) continue;
        const label = el.labels?.[0]?.textContent?.trim() || "";
        const identity = [i, el.type, el.id, el.name, el.placeholder, label,
            el.getAttribute("aria-label") || "", el.form?.id || "", el.form?.action || ""];
        if (identity.some(part => String(part).length > 512 || sensitive.test(part))) continue;
        if (collecting) {
            const value = el.value;
            if (!value || value.length > budget || fields.length === 32) continue;
            fields.push({identity, value});
            budget -= value.length;
        } else if (!el.value) {
            const match = saved.fields.find(f => identity.every((part, index) => f.identity[index] === part));
            if (match && typeof match.value === "string" && !el.value) el.value = match.value;
        }
    }
    if (collecting) {
        if (!fields.length && !this.scrollX && !this.scrollY) return null;
        return JSON.stringify({fields, x: this.scrollX, y: this.scrollY});
    }
    if (this.history.scrollRestoration !== "manual" && !this.scrollX && !this.scrollY) {
        this.scrollTo(saved.x, saved.y);
    }
})
