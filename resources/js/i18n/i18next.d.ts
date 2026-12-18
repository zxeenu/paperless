import "i18next";
import type { defaultNS, resources } from "./index";

// Checks every key and its interpolation values against the English resources.
declare module "i18next" {
    interface CustomTypeOptions {
        defaultNS: typeof defaultNS;
        resources: (typeof resources)["en"];
    }
}
