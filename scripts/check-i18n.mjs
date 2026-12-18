// Fails when interface text is written into the frontend instead of the translation files
// (resources/js/i18n/): words between JSX tags, and string literals given to props and object keys
// that hold text people read (label, title, placeholder…).
//
// Text with no letters (symbols, numbers) is fine, and so are the names in `ALLOWED`. To keep
// anything else, put `// i18n-ignore` on the line before it, with the reason.
//
// Files still waiting to be translated are listed in resources/js/i18n/untranslated.json; once a
// file is translated, take it off the list. A listed file with no text left fails too, so the list
// only shrinks.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import ts from "typescript";

const ROOT = new URL("..", import.meta.url).pathname;
const SOURCE = join(ROOT, "resources/js");
const UNTRANSLATED = join(SOURCE, "i18n/untranslated.json");

/** Props and object keys whose string value people read. */
const TEXT_KEYS = new Set([
    "label",
    "title",
    "description",
    "placeholder",
    "message",
    "aria-label",
    "alt",
    "confirm",
    "cancel",
    "error",
    "nothingFoundMessage",
    "loaderLabel",
    "body",
    "subject",
    "noun",
]);

/** Names that stay as they are in every language. */
const ALLOWED = new Set(["Paperless", "Telegram", "PDF", "PDFs", "UTC", "ID", "Mailpit"]);

/** Skipped: generated types, and the translations themselves. */
const SKIPPED = ["types/", "i18n/"];

function files(directory) {
    return readdirSync(directory).flatMap((name) => {
        const path = join(directory, name);
        if (statSync(path).isDirectory()) return files(path);
        return /\.tsx?$/.test(name) ? [path] : [];
    });
}

function isWords(text) {
    const trimmed = text.replace(/\s+/g, " ").trim();
    if (!/\p{L}/u.test(trimmed)) return false;

    return !ALLOWED.has(trimmed);
}

function ignored(source, node) {
    const line = source.getLineAndCharacterOfPosition(node.getStart(source)).line;
    const previous = source.text.split("\n")[line - 1] ?? "";
    const current = source.text.split("\n")[line] ?? "";

    return previous.includes("i18n-ignore") || current.includes("i18n-ignore");
}

/** The literal text of a string or template, or `null` when it isn't one. */
function literalText(node) {
    if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return node.text;
    if (ts.isTemplateExpression(node)) {
        return [node.head.text, ...node.templateSpans.map((span) => span.literal.text)].join(" ");
    }

    return null;
}

function findings(path) {
    const text = readFileSync(path, "utf8");
    const source = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
    const found = [];

    // Literals already reported through the prop or tag they're in, so each is named once.
    const reported = new Set();
    const report = (node, value) => {
        node.forEachChild?.((child) => reported.add(child.getStart(source)));
        markLiterals(node);
        if (!isWords(value) || ignored(source, node)) return;
        const { line } = source.getLineAndCharacterOfPosition(node.getStart(source));
        found.push(`${relative(ROOT, path)}:${line + 1}: ${value.replace(/\s+/g, " ").trim()}`);
    };

    const markLiterals = (node) => {
        if (
            ts.isStringLiteral(node) ||
            ts.isTemplateExpression(node) ||
            ts.isNoSubstitutionTemplateLiteral(node)
        ) {
            reported.add(node.getStart(source));
        }
        ts.forEachChild(node, markLiterals);
    };

    const textValue = (expression) => {
        const literal = literalText(expression);
        if (literal !== null) return literal;
        // `cond ? "Yes" : "No"` and `a ?? "None"` still hand people a literal.
        if (ts.isConditionalExpression(expression)) {
            return [textValue(expression.whenTrue), textValue(expression.whenFalse)]
                .filter(Boolean)
                .join(" ");
        }
        if (ts.isBinaryExpression(expression)) {
            const operator = expression.operatorToken.kind;
            // `a && "Text"` renders only its right side; a comparison renders a boolean.
            if (operator === ts.SyntaxKind.AmpersandAmpersandToken) {
                return textValue(expression.right);
            }
            if (
                operator !== ts.SyntaxKind.QuestionQuestionToken &&
                operator !== ts.SyntaxKind.BarBarToken &&
                operator !== ts.SyntaxKind.PlusToken
            ) {
                return null;
            }
            return [textValue(expression.left), textValue(expression.right)]
                .filter(Boolean)
                .join(" ");
        }
        if (ts.isParenthesizedExpression(expression)) return textValue(expression.expression);

        return null;
    };

    const visit = (node) => {
        if (ts.isJsxText(node)) {
            report(node, node.text);
        } else if (ts.isJsxExpression(node) && node.expression && ts.isJsxElement(node.parent)) {
            const value = textValue(node.expression);
            if (value) report(node, value);
        } else if (ts.isJsxAttribute(node) && TEXT_KEYS.has(node.name.getText(source))) {
            const initializer = node.initializer;
            if (initializer && ts.isStringLiteral(initializer)) report(node, initializer.text);
            if (initializer && ts.isJsxExpression(initializer) && initializer.expression) {
                const value = textValue(initializer.expression);
                if (value) report(node, value);
            }
        } else if (
            ts.isPropertyAssignment(node) &&
            TEXT_KEYS.has(node.name.getText(source).replace(/["']/g, ""))
        ) {
            const value = textValue(node.initializer);
            if (value) report(node, value);
        } else if (
            (ts.isStringLiteral(node) ||
                ts.isNoSubstitutionTemplateLiteral(node) ||
                ts.isTemplateExpression(node)) &&
            !reported.has(node.getStart(source)) &&
            !ts.isImportDeclaration(node.parent) &&
            !ts.isLiteralTypeNode(node.parent)
        ) {
            // Anywhere else, a literal that reads like a sentence: a capital, then more words, or
            // a value (`Decided ${date}`).
            const value = literalText(node) ?? "";
            const shape = ts.isTemplateExpression(node)
                ? [node.head.text, ...node.templateSpans.map((span) => span.literal.text)].join(
                      "{}",
                  )
                : value;
            // In other props, a capital then lowercase, so formats such as `DD MMM YYYY` pass.
            const sentence = ts.isJsxAttribute(node.parent)
                ? /^\p{Lu}\p{Ll}*[\s,']+[\p{L}{]/u
                : /^\p{Lu}\p{L}*[\s,']+[\p{L}{]/u;
            if (sentence.test(shape.trim())) report(node, value);
        }

        ts.forEachChild(node, visit);
    };
    visit(source);

    return found;
}

const untranslated = new Set(JSON.parse(readFileSync(UNTRANSLATED, "utf8")));
const problems = [];
const stillListed = [];

for (const path of files(SOURCE)) {
    const name = relative(SOURCE, path);
    if (SKIPPED.some((prefix) => name.startsWith(prefix))) continue;

    const found = findings(path);
    if (untranslated.has(name)) {
        if (found.length === 0) stillListed.push(name);
        untranslated.delete(name);
    } else {
        problems.push(...found);
    }
}

for (const name of stillListed) {
    problems.push(
        `resources/js/${name}: has no text left to translate; take it off untranslated.json`,
    );
}
for (const name of untranslated) {
    problems.push(`resources/js/${name}: listed in untranslated.json but doesn't exist`);
}

// Every other language follows English: no keys English lacks (a typo or a key since removed), and
// the same {{values}} and <tags> in each string, so nothing goes missing from the sentence.
/** A namespace's strings by dotted key, with a plural's forms under their base key. */
function strings(value, prefix = "", into = new Map()) {
    for (const [key, entry] of Object.entries(value)) {
        const path = prefix ? `${prefix}.${key}` : key;
        if (typeof entry === "string")
            into.set(path.replace(/_(zero|one|two|few|many|other)$/, ""), entry);
        else strings(entry, path, into);
    }
    return into;
}
const placeholders = (text) => (text.match(/\{\{\s*\w+\s*\}\}|<\/?\w+>/g) ?? []).sort().join(" ");

const I18N = join(SOURCE, "i18n");
for (const language of readdirSync(I18N)) {
    if (language === "en" || !statSync(join(I18N, language)).isDirectory()) continue;
    for (const file of readdirSync(join(I18N, language))) {
        const english = strings(JSON.parse(readFileSync(join(I18N, "en", file), "utf8")));
        const translated = strings(JSON.parse(readFileSync(join(I18N, language, file), "utf8")));
        for (const [key, text] of translated) {
            const where = `resources/js/i18n/${language}/${file}: ${key}`;
            if (!english.has(key)) problems.push(`${where}: not in English`);
            else if (placeholders(text) !== placeholders(english.get(key))) {
                problems.push(`${where}: values or tags differ from English`);
            }
        }
    }
}

if (process.argv.includes("--list")) {
    for (const path of files(SOURCE)) {
        const name = relative(SOURCE, path);
        if (!SKIPPED.some((prefix) => name.startsWith(prefix)) && findings(path).length > 0) {
            console.log(name);
        }
    }
    process.exit(0);
}

if (problems.length > 0) {
    console.error("Interface text belongs in resources/js/i18n/ (see the inertia-frontend skill):");
    for (const problem of problems) console.error(`  ${problem}`);
    process.exit(1);
}
