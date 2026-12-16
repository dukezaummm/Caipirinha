import assert from "node:assert/strict";
import test from "node:test";
import { crashCodeExplanation } from "../src/crash-code-details.ts";
import { en } from "../src/i18n/en.ts";
import { pt } from "../src/i18n/pt.ts";

const known = ["0xc0000005", "0x887a0005", "0x887a0006", "0x80000003", "0xc00000fd", "0xe06d7363", "0xc000001d", "0xc0000094"];

test("shows localized, cause-neutral explanations for the known codes", () => {
  for (const code of known) {
    assert.equal(crashCodeExplanation(code.toUpperCase(), pt.crash.codeDetails, pt.crash.codes), pt.crash.codeDetails[code]);
    assert.equal(crashCodeExplanation(code.toUpperCase(), en.crash.codeDetails, en.crash.codes), en.crash.codeDetails[code]);
  }
});

test("every code with a short name has its explanation, except the immediate termination", () => {
  for (const code of Object.keys(pt.crash.codes)) {
    if (code === "0xc0000409") continue;
    assert.ok(pt.crash.codeDetails[code], `pt ${code}`);
    assert.ok(en.crash.codeDetails[code], `en ${code}`);
  }
});

test("0xc0000409 is the immediate termination, with no cause named", () => {
  assert.equal(pt.crash.codes["0xc0000409"], "encerramento imediato");
  assert.equal(crashCodeExplanation("0xc0000409", pt.crash.codeDetails, pt.crash.codes), null);
  assert.ok(pt.crash.failFast.length > 0 && en.crash.failFast.length > 0);
});

test("uses a neutral localized fallback for an unknown code", () => {
  assert.equal(crashCodeExplanation("0xdeadbeef", pt.crash.codeDetails, pt.crash.codes), pt.crash.codeDetails.unknown);
  assert.equal(crashCodeExplanation("0xdeadbeef", en.crash.codeDetails, en.crash.codes), en.crash.codeDetails.unknown);
  assert.equal(crashCodeExplanation(null, pt.crash.codeDetails, pt.crash.codes), null);
});

test("the outside program window says the presence proves nothing", () => {
  assert.match(pt.crash.outsideCaveat, /não prova/);
  assert.match(en.crash.outsideCaveat, /does not prove/);
});
