import UserLog from "@/components/UserLog";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["UserLogPageProps"];

export default function UsersLog(props: PageProps) {
    return (
        <UserLog
            props={props}
            description={`Changes to ${props.user.email} made in this organization, and to their account itself.`}
        />
    );
}
