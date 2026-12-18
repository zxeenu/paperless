import { useTranslation } from "react-i18next";
import UserLog from "@/components/UserLog";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["UserLogPageProps"];

export default function UsersLog(props: PageProps) {
    const { t } = useTranslation("users");

    return (
        <UserLog
            props={props}
            description={t("log.changesToMadeIn", { email: props.user.email })}
        />
    );
}
