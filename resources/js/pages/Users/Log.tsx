import { useTranslation } from "react-i18next";
import UserLog from "@/components/UserLog";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["UserLogPageProps"];

export default function UsersLog(props: PageProps) {
    const { t } = useTranslation("users");

    return (
        <UserLog
            props={props}
            path={url.GET("/users/{user}/log", { params: { path: { user: props.user.id } } })}
            description={t("log.changesToMadeIn", { email: props.user.email })}
        />
    );
}
