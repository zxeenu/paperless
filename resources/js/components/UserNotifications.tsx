import { useEcho } from "@laravel/echo-react";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { type ServerMessage, showServerMessage } from "@/lib/messages";

/** Shows the messages the server sends to the signed-in user over Reverb. */
export default function UserNotifications() {
    const { user_id: userId } = useSharedPageProps();

    if (!userId) return null;

    return <UserChannel key={userId} userId={userId} />;
}

function UserChannel({ userId }: { userId: string }) {
    useEcho<ServerMessage>(`users.${userId}`, ".UserNotified", showServerMessage);

    return null;
}
