import { Anchor, Checkbox } from "@mantine/core";
import { Fragment } from "react";
import { useTranslation } from "react-i18next";
import type { components } from "@/types/api";

type LegalAgreementItem = components["schemas"]["LegalAgreement"];

/** The documents' titles as a sentence's list ("A, B and C"), each a link to read it in a new tab. */
export function AgreementLinks({ agreements }: { agreements: LegalAgreementItem[] }) {
    const { i18n } = useTranslation();
    const parts = new Intl.ListFormat(i18n.language, { type: "conjunction" }).formatToParts(
        agreements.map((agreement) => agreement.title),
    );
    let next = 0;

    return parts.map((part) => {
        if (part.type === "literal")
            // A separator is keyed by the title it comes before.
            return <Fragment key={`before-${agreements[next]?.sha256}`}>{part.value}</Fragment>;
        const agreement = agreements[next++];

        return (
            <Anchor key={agreement.sha256} href={agreement.href} target="_blank" inherit>
                {agreement.title}
            </Anchor>
        );
    });
}

/** "I agree to the terms…", needed to sign up or join once any document is published. */
export default function LegalAgreement({
    agreements,
    checked,
    onChange,
    error,
}: {
    agreements: LegalAgreementItem[];
    checked: boolean;
    onChange: (checked: boolean) => void;
    error?: string;
}) {
    const { t } = useTranslation("public");
    if (agreements.length === 0) return null;

    return (
        <Checkbox
            checked={checked}
            onChange={(event) => onChange(event.currentTarget.checked)}
            error={error}
            label={
                <>
                    {t("legal.iAgreeTo")} <AgreementLinks agreements={agreements} />
                </>
            }
        />
    );
}
