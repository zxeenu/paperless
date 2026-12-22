/**
 * The made-up people, documents and signatures the end-to-end tests use: a purchase request at
 * Kashikeyo Inc., a made-up company, approved by Finance and then the Managing Director.
 */

export const LANGUAGES = (process.env.LANGUAGES ?? "en,dv").split(",") as Language[];
export type Language = "en" | "dv";

export const APP_URL = (process.env.APP_URL ?? "https://paperless.localhost").replace(/\/$/, "");

export const ORGANIZATION = {
    slug: "kashikeyo",
    domain: `kashikeyo.${new URL(APP_URL).hostname}`,
    name: "Kashikeyo Inc.",
    dv: "ކަށިކެޔޮ އިންކ.",
};
export const ORG_URL = `https://${ORGANIZATION.domain}`;
export const PASSWORD = "password";

export interface Person {
    name: string;
    dv?: string;
    email: string;
}

/** Sets the organization up and shows in no screenshot: the rest are ordinary members. */
export const OFFICE: Person = { name: "Kashikeyo Office", email: "office@kashikeyo.example" };
/** Asks for the approval. */
export const REQUESTER: Person = {
    name: "Aishath Nadha",
    dv: "އައިޝަތު ނަދާ",
    email: "nadha@kashikeyo.example",
};
export const FINANCE: Person = {
    name: "Hassan Zahir",
    dv: "ޙަސަން ޒާހިރު",
    email: "zahir@kashikeyo.example",
};
export const DIRECTOR: Person = {
    name: "Mariyam Shifa",
    dv: "މަރިޔަމް ޝިފާ",
    email: "shifa@kashikeyo.example",
};
export const PEOPLE = [REQUESTER, FINANCE, DIRECTOR];

/** Made-up signatures, as pen strokes, by email. */
export const STROKES: Record<string, string> = {
    [FINANCE.email]:
        "M20 78 C34 20 48 12 46 60 C45 92 40 96 44 70 C52 40 74 34 76 18 M74 20 C66 60 64 90 70 92 C82 90 86 58 98 58 C108 58 92 88 104 88 C116 88 118 60 128 60 C138 60 124 90 138 86 C154 80 156 56 166 58 C176 62 160 88 178 84 C206 76 232 70 290 62 M30 108 C110 96 200 96 262 100",
    [DIRECTOR.email]:
        "M18 88 C22 40 34 16 42 22 C50 30 40 78 46 78 C54 76 62 24 72 26 C82 30 68 86 80 86 C94 84 96 60 106 60 C114 62 102 88 116 86 C130 82 128 58 140 60 C150 64 134 92 152 84 C180 64 190 12 200 16 C210 24 178 110 166 124 C158 130 160 112 190 92 C220 74 244 84 292 70",
};

export const PURCHASE = {
    en: {
        filename: "Purchase request PR-2026-114.pdf",
        workflow: "Laptops for the new office",
        levels: ["Finance", "Management"],
        auditTrail: "english",
        title: "Purchase Request",
        meta: "Kashikeyo Inc. · Reference PR-2026-114 · 20 December 2026",
        sections: [
            [
                "1. What is needed",
                "Equipment for the new office in Hulhumalé, which opens on 1 February 2027.",
            ],
            [
                "2. Why",
                "Eight people move to the new office. Their present computers are more than five years old and can't be moved without interrupting their work.",
            ],
            [
                "3. Price",
                "The lowest of three quotations, with delivery and a two-year warranty. It is within this year's equipment budget.",
            ],
        ],
        columns: ["Item", "Quantity", "Price (MVR)"],
        rows: [
            ["Laptop, 14-inch", "8", "148,000"],
            ["Docking station", "8", "28,800"],
            ["Laser printer", "1", "9,200"],
            ["Total", "", "186,000"],
        ],
        signatures: ["Finance Manager", "Managing Director"],
    },
    dv: {
        filename: "ގަތުމުގެ އެދުން.pdf",
        workflow: "އާ އޮފީހަށް ލެޕްޓޮޕް ގަތުން",
        levels: ["ފައިނޭންސް", "މެނޭޖްމަންޓް"],
        auditTrail: "language",
        title: "ގަތުމުގެ އެދުން",
        meta: "ކަށިކެޔޮ އިންކ. · ނަންބަރު PR-2026-115 · 20 ޑިސެމްބަރު 2026",
        sections: [
            ["1. ބޭނުންވާ ތަކެތި", "1 ފެބުރުއަރީ 2027 ގައި ހުޅުވާ، ހުޅުމާލޭގެ އާ އޮފީހަށް ބޭނުންވާ ތަކެތި."],
            [
                "2. ސަބަބު",
                "އާ އޮފީހަށް އަށް މުވައްޒަފުން ބަދަލުވާނެއެވެ. އެމީހުން މިހާރު ބޭނުންކުރާ ކޮމްޕިއުޓަރުތަކަކީ ފަސް އަހަރަށްވުރެ ބާ ކޮމްޕިއުޓަރުތަކެކެވެ.",
            ],
            ["3. އަގު", "މިއީ ތިން ތަނަކުން ހޯދި އަގުތަކުގެ ތެރެއިން އެންމެ ހެޔޮ އަގެވެ. މި އަހަރުގެ ބަޖެޓުން މި ޚަރަދު ކުރެވޭނެއެވެ."],
        ],
        columns: ["ތަކެތި", "އަދަދު", "އަގު (ރުފިޔާ)"],
        rows: [
            ["ލެޕްޓޮޕް", "8", "148,000"],
            ["ޑޮކިންގ ސްޓޭޝަން", "8", "28,800"],
            ["ޕްރިންޓަރު", "1", "9,200"],
            ["ޖުމްލަ", "", "186,000"],
        ],
        signatures: ["ފައިނޭންސް މެނޭޖަރު", "މެނޭޖިންގ ޑިރެކްޓަރު"],
    },
};
