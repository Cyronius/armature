# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Check the closed-tab field policy inside a real document."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile

script = (Path(__file__).resolve().parents[2] / "ports/servoshell/desktop/tab_state.js").read_text()
fixture = """<!doctype html><title>Draft recovery</title>
<label>Notes <input id="note"></label>
<textarea name="message" id="message"></textarea>
<input autocomplete="off">
<input autocomplete="one-time-code">
<form autocomplete="off"><input></form>
<input type="hidden"><input type="tel"><input type="email"><input type="number">
<input name="pin"><input aria-label="Card number"><input placeholder="Security code">
<label>Passcode<input></label><input hidden><input disabled><input readonly>
<input value="another editor"><input style="display:none"><input id="oversize">
<script>
const tabState = SCRIPT;
const here = location.href;
const check = (result, message) => console.log((result ? "PASS " : "FAIL ") + message);
const capture = () => JSON.parse(tabState.call(window, here, null));
const restore = (saved, url=here) => tabState.call(window, url, saved);
const all = [...document.querySelectorAll("input,textarea")];
for (const field of all) field.value = "987";
const [note,message] = all;
note.value = 'river "quoted" <tag>';
message.value = 'one\\ntwo';
document.getElementById("oversize").value = "x".repeat(20000);
const saved = capture();
check(saved.fields.length === 2 && !JSON.stringify(saved).includes("987"), "exclude protected controls");
const secret = document.body.appendChild(document.createElement("input"));
secret.type = "password";
check(capture() === null, "exclude login pages");
secret.remove();
for (const field of all) field.value = "";
restore(saved, here + "#another");
check(!note.value && !message.value, "different URL");
message.value = "new work";
note.name = "other";
restore(saved);
check(!note.value && message.value === "new work", "changed identity or edited field");
note.removeAttribute("name");
message.value = "";
note.autocomplete = "off";
restore(saved);
check(!note.value && message.value === 'one\\ntwo', "opt out on restore");
note.removeAttribute("autocomplete");
restore(saved);
check(note.value === 'river "quoted" <tag>' && all.slice(2).every(field => !field.value), "restore plain text only");
note.focus();
note.setSelectionRange(1,4,"backward");
const selected = capture();
note.value = "";
note.blur();
restore(selected);
check(document.activeElement === note && note.selectionStart === 1 && note.selectionEnd === 4,
    "restore active editor and selection");
note.value = "";
message.focus();
restore(selected);
check(document.activeElement === message, "respect a new focus choice");
message.blur();
note.value = "new edit";
restore(selected);
check(note.value === "new edit" && document.activeElement !== note, "keep newer work and focus");
note.value = "";
note.style.visibility = "hidden";
restore(selected);
check(!note.value && document.activeElement !== note, "skip invisible editor");
const choices = document.body.appendChild(document.createElement("div"));
choices.innerHTML = '<label>Cover confirmed<input type=checkbox></label><input type=checkbox name=updates checked>' +
    '<input type=checkbox name=declined autocomplete=off><input type=checkbox name=hidden hidden>' +
    '<fieldset disabled><input type=checkbox name=disabled></fieldset>';
const [cover,updates,...excluded] = choices.querySelectorAll("input");
cover.checked = true;
updates.checked = false;
for (const el of excluded) el.checked = true;
const draft = capture();
check(draft.fields.filter(f => "checked" in f).length === 2, "only eligible changed choices");
let events = 0;
choices.onchange = choices.oninput = () => events++;
cover.checked = false;
updates.checked = true;
cover.value = "new";
updates.defaultChecked = false;
restore(draft);
check(!cover.checked && updates.checked, "skip changed checkbox value or default");
cover.removeAttribute("value");
updates.defaultChecked = true;
restore(draft);
check(cover.checked && !updates.checked && !events, "restore both checking and unchecking without events");
cover.checked = false;
cover.indeterminate = true;
restore(draft);
check(!cover.checked && cover.indeterminate, "preserve a mixed state");
const plan = document.body.appendChild(document.createElement("textarea"));
plan.name = "plan";
plan.defaultValue = "Max attempts";
const hasPlan = snapshot => snapshot.fields.some(field => field.identity[3] === plan.name);
check(!hasPlan(capture()), "skip untouched prefilled notes");
plan.value = "Max attempts 5";
plan.focus();
plan.setSelectionRange(4, 12);
const edit = capture();
plan.blur();
plan.defaultValue = plan.value = "Updated elsewhere";
restore(edit);
check(plan.value === "Updated elsewhere", "ignore changed default");
plan.defaultValue = "Max attempts";
restore(edit);
check(plan.value === "Updated elsewhere", "respect newer page value");
plan.value = plan.defaultValue;
restore(edit);
check(plan.value === "Max attempts 5" && document.activeElement === plan &&
    plan.selectionStart === 4 && plan.selectionEnd === 12, "restore prefilled notes and selection");
plan.value = "";
const deletion = capture();
plan.value = plan.defaultValue;
restore(deletion);
check(plan.value === "", "keep deliberate deletion");
plan.defaultValue = "x".repeat(16384);
plan.value = "small";
check(!hasPlan(capture()), "include original note in capture budget");
const label = document.body.appendChild(document.createElement("label"));
label.textContent = "Purchase notes";
const purchase = label.appendChild(document.createElement("input"));
purchase.defaultValue = "Office printer ";
const captured = () => capture()?.fields.some(field => field.identity[5] === label.textContent);
check(!captured(), "skip an unedited prefilled text input");
purchase.value += "elm 270";
purchase.focus();
purchase.setSelectionRange(18, 21, "backward");
const quote = capture();
purchase.blur();
purchase.defaultValue = purchase.value = "Updated price";
restore(quote);
check(purchase.value === "Updated price", "skip a prefilled input with a changed default");
purchase.defaultValue = "Office printer ";
restore(quote);
check(purchase.value === "Updated price", "respect a newer edit in a prefilled input");
purchase.value = purchase.defaultValue;
label.firstChild.data = "Something else";
restore(quote);
check(purchase.value === purchase.defaultValue, "respect a changed label");
label.firstChild.data = "Purchase notes";
purchase.autocomplete = "off";
restore(quote);
check(purchase.value === purchase.defaultValue, "respect a new opt-out on a prefilled input");
purchase.removeAttribute("autocomplete");
restore(quote);
check(purchase.value === "Office printer elm 270" && document.activeElement === purchase &&
    purchase.selectionStart === 18 && purchase.selectionEnd === 21 && purchase.selectionDirection === "backward",
    "recover a labelled prefilled text input with its selection");
purchase.value = "";
const cleared = capture();
purchase.value = purchase.defaultValue;
restore(cleared);
check(purchase.value === "", "preserve an explicit deletion in a prefilled input");
purchase.defaultValue = "a".repeat(16384);
purchase.value = "new";
check(!captured(), "count the prefilled input and its edit against the same budget");
purchase.defaultValue = "first\\nline";
purchase.value = "firstline";
check(!captured(), "ignore line breaks stripped from a single-line control");
const handoff = document.body.appendChild(document.createElement("label"));
handoff.innerHTML = '<b>Draft</b> handoff <span><textarea name="verdict">Ready if checks pass.</textarea></span>';
const verdict = handoff.querySelector("textarea");
verdict.value += " Hold";
verdict.focus();
verdict.setSelectionRange(7, 9);
const qa = capture();
const verdictRecord = snapshot => snapshot?.fields.find(field => field.identity[3] === "verdict");
check(verdictRecord(qa)?.identity[5] === "Draft handoff", "exclude nested default text from field labels");
verdict.value = verdict.defaultValue;
verdict.blur();
restore(qa);
check(verdict.value.endsWith(" Hold") && verdict.selectionStart === 7 && verdict.selectionEnd === 9,
    "restore the QA verdict when the default mentions checks passing");
handoff.append(" verification code");
check(!verdictRecord(capture()), "keep sensitive label text after the field");
handoff.lastChild.remove();
handoff.firstElementChild.textContent = "Password";
check(!verdictRecord(capture()), "keep sensitive label text before the field");
handoff.remove();
const receipts = document.body.appendChild(document.createElement("table"));
const row = text => '<tr><td><input type=checkbox></td><td>' + text + '</td></tr>';
receipts.innerHTML = row("Train") + row("Meal") + row("Meal") + row("Debit card") + row("Hotel");
const [rail, meal, otherMeal, debit, hotel] = receipts.querySelectorAll("input");
for (const entry of [rail,meal,otherMeal,debit,hotel]) entry.checked = true;
const reviews = capture();
const rowFields = snapshot => snapshot.fields.filter(field => field.identity[9]?.startsWith?.("tr:"));
check(rowFields(reviews).length === 2, "capture only distinct eligible anonymous review rows");
for (const entry of [rail,meal,otherMeal,debit,hotel]) entry.checked = false;
restore(reviews);
check(rail.checked && hotel.checked && !meal.checked && !otherMeal.checked && !debit.checked,
    "restore unique review rows without touching duplicates or sensitive entries");
rail.checked = hotel.checked = false;
receipts.rows[0].cells[1].textContent = "Taxi";
receipts.rows[2].cells[1].textContent = "Hotel";
restore(reviews);
check(!rail.checked && !hotel.checked && !otherMeal.checked, "reject changed and newly ambiguous rows");
receipts.rows[0].cells[1].textContent = "Train";
receipts.rows[0].cells[1].appendChild(document.createElement("input"));
restore(reviews);
check(!rail.checked, "do not guess between controls in a row");
receipts.remove();
// The only field follows a plain paragraph. Reproduce a dispatch note
// without a programmatic label, then change one condition at a time.
document.body.innerHTML = '<p>Draft for the morning shift</p> <input value="Lines ">';
const prompt = document.querySelector("p");
const lines = document.querySelector("input");
lines.value += "e44 w38";
lines.focus();
lines.setSelectionRange(6, 9);
const morning = capture();
check(morning?.fields.length === 1, "save an edit after a plain prompt");
lines.blur();
lines.value = lines.defaultValue;
prompt.textContent = "Draft for the evening shift";
restore(morning);
check(lines.value === "Lines ", "skip a different prompt");
prompt.textContent = "Security code";
lines.value = "1234";
check(!capture()?.fields.length, "skip sensitive instructions");
prompt.textContent = "Draft for the morning shift";
prompt.hidden = true;
check(!capture()?.fields.length, "do not use a hidden prompt");
prompt.hidden = false;
const another = document.body.appendChild(lines.cloneNode(true));
check(!capture()?.fields.length, "do not infer prompts on ambiguous forms");
lines.value = lines.defaultValue;
restore(morning);
check(lines.value === "Lines ", "reject a second field introduced after capture");
another.remove();
lines.defaultValue = lines.value = "Trains ";
restore(morning);
check(lines.value === "Trains ", "require the original field default");
lines.defaultValue = "Lines ";
lines.value = "New work";
restore(morning);
check(lines.value === "New work", "preserve a newer entry");
lines.value = lines.defaultValue;
restore(morning);
check(lines.value === "Lines e44 w38" && document.activeElement === lines &&
    lines.selectionStart === 6 && lines.selectionEnd === 9, "restore draft and caret after the same prompt");
document.body.innerHTML = '<a href="#first">First</a><a id="terms" href="#terms">Terms</a>';
const terms = document.getElementById("terms");
const reading = {fields: [], link: {index: 1, id: terms.id, href: terms.href}, x: 0, y: 0};
terms.href = "#other";
restore(reading);
check(document.activeElement !== terms, "reject changed destination");
terms.href = "#terms";
document.links[0].focus();
restore(reading);
check(document.activeElement === document.links[0], "honor a newer focus choice");
document.activeElement.blur();
terms.hidden = true;
restore(reading);
check(document.activeElement !== terms, "ignore a hidden target");
terms.hidden = false;
restore(reading);
check(document.activeElement === terms && !location.hash, "resume at a link without activating it");
document.body.innerHTML = '<label><input type="checkbox" name="driver">Driver has loading pass</label>' +
    '<label><input type="checkbox">Remember password</label><label><input type="checkbox">Show pass code</label>' +
    '<input type="checkbox" name="pass"><label>Loading pass<input></label>' +
    '<form><label><input type="radio" name="gate" checked>North</label>' +
    '<label><input type="radio" name="gate">South</label><label><input type="radio" name="gate">West</label></form>' +
    '<form><input type="radio" name="gate" checked><input type="radio" name="gate"></form>';
const [driver,remember,show,pass,editor,north,south,west,first,second] = document.querySelectorAll("input");
for (const el of [driver,remember,show,pass,south,second]) el.checked = true;
editor.value = "private";
const receiving = capture();
check(receiving?.fields.length === 2 && !JSON.stringify(receiving).includes("private"),
    "exclude sensitive fields and duplicate radio options while saving ordinary choices");
let restoredEvents = 0;
document.body.onchange = document.body.oninput = () => restoredEvents++;
for (const el of [driver,remember,show,pass]) el.checked = false;
north.checked = first.checked = true;
restore(receiving);
check(driver.checked && !remember.checked && !show.checked && !pass.checked, "recover only the non-secret checkbox");
check(south.checked && !north.checked && first.checked && !restoredEvents, "restore one radio group without input events");
west.checked = true;
restore(receiving);
check(west.checked, "keep a newer choice in a radio group");
north.checked = true;
west.disabled = true;
restore(receiving);
check(north.checked, "skip the whole group if an option is disabled");
west.disabled = false;
west.value = "elsewhere";
restore(receiving);
check(north.checked, "skip a changed option even when it was not selected");
west.removeAttribute("value");
north.defaultChecked = north.checked = false;
restore(receiving);
check(!south.checked, "skip a changed radio default");
south.checked = true;
const noDefault = capture();
south.checked = false;
restore(noDefault);
check(south.checked, "restore a selection where the form had no default");
west.autocomplete = "off";
check(!capture().fields.some(f => f.identity[1] === "radio"), "honor autocomplete off on a sibling");
west.removeAttribute("autocomplete");
west.hidden = true;
check(!capture().fields.some(f => f.identity[1] === "radio"), "reject a group with hidden options");
west.hidden = false;
west.value = "token";
check(!capture().fields.some(f => f.identity[1] === "radio"), "reject a sensitive sibling");
console.log("DONE");
</script>"""
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    page = root / "recovery.html"
    page.write_text(fixture.replace("SCRIPT", script))
    binary = sys.argv[1] if len(sys.argv) > 1 else "target/release/servoshell"
    run = subprocess.run(
        [binary, "--headless", "-x", "--config-dir=" + str(root / "profile"), page.as_uri()],
        text=True,
        capture_output=True,
        env=dict(os.environ, LIBGL_ALWAYS_SOFTWARE="1"),
        timeout=30,
    )
    log = run.stdout + run.stderr
    print(log)
    # Each top-level check emits one verdict. Detect early exits without
    # keeping a second count in sync with the fixture.
    expected = fixture.count("\ncheck(")
    passed = sum(line.startswith("PASS ") for line in log.splitlines())
    if run.returncode or "DONE" not in log or "FAIL" in log or not expected or passed != expected:
        sys.exit(f"Check closed-tab restoration ({passed}/{expected} passed)")
