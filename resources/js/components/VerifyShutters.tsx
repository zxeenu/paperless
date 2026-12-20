import { useTranslation } from "react-i18next";
import Shutters from "@/components/Shutters";
import VerifyPanel, {
    VerifyChecker,
    VerifyHeading,
    VerifyPoints,
    VerifySignedInLink,
} from "@/components/VerifyPanel";

/** The PDF checker over the landing page. */
export default function VerifyShutters({
    opened,
    onClose,
}: {
    opened: boolean;
    onClose: () => void;
}) {
    const { t } = useTranslation("public");

    return (
        <Shutters
            opened={opened}
            onClose={onClose}
            label={t("verifyPdf.title")}
            about={
                <>
                    <VerifyHeading centered={false} />
                    <VerifyPoints stacked />
                </>
            }
            narrow={<VerifyPanel />}
        >
            <VerifyChecker />
            <VerifySignedInLink />
        </Shutters>
    );
}
