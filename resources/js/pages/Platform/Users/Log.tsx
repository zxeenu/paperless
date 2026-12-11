import UserLog from "@/components/UserLog";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["UserLogPageProps"];

export default function PlatformUsersLog(props: PageProps) {
    return (
        <UserLog
            props={props}
            description={`Every change to ${props.user.email}, in every organization.`}
        />
    );
}
