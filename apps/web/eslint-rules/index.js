// @ts-check
/**
 * Local ESLint rules for the Hebrew RTL web app (no third-party plugin needed).
 *
 * no-physical-direction: forbids physical left/right style properties in JS/TSX
 *   (inline `style={{...}}`, `el.style.marginLeft = ...`, `style.setProperty('margin-left', ...)`).
 *   Use logical properties (marginInlineStart, insetInlineEnd, textAlign: 'start', ...).
 * no-hebrew-literals: forbids Hebrew characters in source; UI strings live in src/he.json.
 */

/** @type {RegExp} camelCase physical properties */
const PHYSICAL_CAMEL =
  /^(?:left|right|(?:margin|padding|border|scrollMargin|scrollPadding)(?:Left|Right)(?:Width|Style|Color)?|border(?:Top|Bottom)(?:Left|Right)Radius)$/;

/** @type {RegExp} kebab-case physical properties */
const PHYSICAL_KEBAB =
  /^(?:left|right|(?:margin|padding|border|scroll-margin|scroll-padding)-(?:left|right)(?:-(?:width|style|color))?|border-(?:top|bottom)-(?:left|right)-radius)$/;

/** Properties whose left/right *values* are physical. */
const PHYSICAL_VALUE_PROPS = new Set(['textAlign', 'float', 'clear', 'text-align']);
const PHYSICAL_VALUES = new Set(['left', 'right']);

const HEBREW = /[֐-׿יִ-ﭏ]/;

/**
 * @param {any} key  ESTree property key
 * @param {boolean} computed
 * @returns {string | null}
 */
function propertyName(key, computed) {
  /** @type {unknown} */
  const name = key.type === 'Identifier' && !computed ? key.name : key.type === 'Literal' ? key.value : null;
  return typeof name === 'string' ? name : null;
}

/** @param {string} name */
function isPhysicalProperty(name) {
  return PHYSICAL_CAMEL.test(name) || PHYSICAL_KEBAB.test(name);
}

/** @type {import('eslint').Rule.RuleModule} */
const noPhysicalDirection = {
  meta: {
    type: 'problem',
    docs: { description: 'Forbid physical left/right CSS properties and values; use logical properties.' },
    schema: [],
    messages: {
      property: 'Physical CSS property "{{name}}" is not allowed in an RTL app; use the logical equivalent (inline-start / inline-end).',
      value: 'Physical value "{{value}}" for "{{name}}" is not allowed; use "start" / "end" or inline-start / inline-end.',
    },
  },
  create(context) {
    /** @param {any} object  ESTree ObjectExpression */
    function checkStyleObject(object) {
      for (const prop of object.properties) {
        if (prop.type !== 'Property') {
          continue;
        }
        const name = propertyName(prop.key, prop.computed);
        if (name === null) {
          continue;
        }
        if (isPhysicalProperty(name)) {
          context.report({ node: prop.key, messageId: 'property', data: { name } });
        } else if (
          PHYSICAL_VALUE_PROPS.has(name) &&
          prop.value.type === 'Literal' &&
          typeof prop.value.value === 'string' &&
          PHYSICAL_VALUES.has(prop.value.value)
        ) {
          context.report({ node: prop.value, messageId: 'value', data: { name, value: prop.value.value } });
        }
      }
    }

    return {
      /** @param {any} node JSXAttribute */
      JSXAttribute(node) {
        if (
          node.name?.name === 'style' &&
          node.value?.type === 'JSXExpressionContainer' &&
          node.value.expression.type === 'ObjectExpression'
        ) {
          checkStyleObject(node.value.expression);
        }
      },
      AssignmentExpression(node) {
        const target = node.left;
        if (
          target.type === 'MemberExpression' &&
          target.object.type === 'MemberExpression' &&
          target.object.property.type === 'Identifier' &&
          target.object.property.name === 'style'
        ) {
          const name = propertyName(target.property, target.computed);
          if (name !== null && isPhysicalProperty(name)) {
            context.report({ node: target.property, messageId: 'property', data: { name } });
          }
        }
      },
      CallExpression(node) {
        const callee = node.callee;
        const first = node.arguments[0];
        if (
          callee.type === 'MemberExpression' &&
          callee.property.type === 'Identifier' &&
          callee.property.name === 'setProperty' &&
          first?.type === 'Literal' &&
          typeof first.value === 'string' &&
          isPhysicalProperty(first.value)
        ) {
          context.report({ node: first, messageId: 'property', data: { name: first.value } });
        }
      },
    };
  },
};

/** @type {import('eslint').Rule.RuleModule} */
const noHebrewLiterals = {
  meta: {
    type: 'problem',
    docs: { description: 'Forbid Hebrew text in source files; every UI string lives in src/he.json.' },
    schema: [],
    messages: {
      hebrew: 'Hebrew text in source code. Move it to src/he.json and use t("...").',
    },
  },
  create(context) {
    /** @param {any} node @param {unknown} text */
    function check(node, text) {
      if (typeof text === 'string' && HEBREW.test(text)) {
        context.report({ node, messageId: 'hebrew' });
      }
    }
    return {
      Literal(node) {
        check(node, node.value);
      },
      TemplateElement(node) {
        check(node, node.value.cooked ?? node.value.raw);
      },
      /** @param {any} node JSXText */
      JSXText(node) {
        check(node, node.value);
      },
    };
  },
};

export const PHYSICAL_PROPERTY_PATTERN = PHYSICAL_KEBAB;

export default {
  meta: { name: 'shift-tracker-local' },
  rules: {
    'no-physical-direction': noPhysicalDirection,
    'no-hebrew-literals': noHebrewLiterals,
  },
};
