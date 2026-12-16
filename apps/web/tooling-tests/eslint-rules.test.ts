// @vitest-environment node
import { RuleTester } from 'eslint';
import { describe, it } from 'vitest';
import tseslint from 'typescript-eslint';
import local from '../eslint-rules/index.js';

RuleTester.describe = describe;
RuleTester.it = it;

const tester = new RuleTester({
  languageOptions: {
    parser: tseslint.parser,
    parserOptions: { ecmaFeatures: { jsx: true } },
  },
});

const rules = local.rules;

tester.run('no-physical-direction', rules['no-physical-direction'], {
  valid: [
    'const a = <div style={{ marginInlineStart: 4, insetInlineEnd: 0, textAlign: "start" }} />;',
    'el.style.paddingInlineEnd = "1rem";',
    'el.style.setProperty("margin-inline-start", "1rem");',
    'const pos = { left: 1 };', // not a style object
  ],
  invalid: [
    { code: 'const a = <div style={{ marginLeft: 4 }} />;', errors: [{ messageId: 'property' }] },
    { code: 'const a = <div style={{ right: 0, paddingRight: 2 }} />;', errors: 2 },
    { code: 'const a = <div style={{ "border-left-width": 1 }} />;', errors: [{ messageId: 'property' }] },
    { code: 'const a = <div style={{ borderTopLeftRadius: 4 }} />;', errors: [{ messageId: 'property' }] },
    { code: 'const a = <div style={{ textAlign: "left" }} />;', errors: [{ messageId: 'value' }] },
    { code: 'const a = <div style={{ float: "right" }} />;', errors: [{ messageId: 'value' }] },
    { code: 'el.style.marginRight = "1rem";', errors: [{ messageId: 'property' }] },
    { code: 'el.style.setProperty("padding-left", "1rem");', errors: [{ messageId: 'property' }] },
  ],
});

tester.run('no-hebrew-literals', rules['no-hebrew-literals'], {
  valid: ['const a = t("nav.clock");', 'const b = <p>{t("app.name")}</p>;', 'const c = `x ${1}`;'],
  invalid: [
    { code: 'const a = "שעון";', errors: [{ messageId: 'hebrew' }] },
    { code: 'const b = <p>שלום</p>;', errors: [{ messageId: 'hebrew' }] },
    { code: 'const c = `שעה ${1}`;', errors: [{ messageId: 'hebrew' }] },
  ],
});
