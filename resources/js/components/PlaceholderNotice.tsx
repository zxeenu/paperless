import { Alert } from "@mantine/core";
import { IconTools } from "@tabler/icons-react";
import type { ReactNode } from "react";

/** Marks a page whose content is sample data until the feature is built. */
export default function PlaceholderNotice({ children }: { children: ReactNode }) {
    return (
        <Alert
            variant="light"
            color="gray"
            radius="sm"
            icon={<IconTools size={18} />}
            title="Coming soon"
        >
            {children}
        </Alert>
    );
}
