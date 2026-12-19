import { useTranslation } from "react-i18next";
import UserLog from "@/components/UserLog";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["UserLogPageProps"];

export default function PlatformUsersLog(props: PageProps) {
    const { t } = useTranslation("platform");

    return (
        <UserLog
            props={props}
            description={t("log.everyChangeToIn", { email: props.user.email })}
        />
    );
}
