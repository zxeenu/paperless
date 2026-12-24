import { Typography } from "@mantine/core";
import ReactMarkdown from "react-markdown";

/**
 * Markdown a platform admin wrote, such as the terms of service. Raw HTML in it is dropped, and
 * links that aren't web or mail addresses are taken out, so the text can't run script.
 */
export default function Markdown({ children, dir }: { children: string; dir?: "ltr" | "rtl" }) {
    return (
        <Typography dir={dir}>
            <ReactMarkdown skipHtml>{children}</ReactMarkdown>
        </Typography>
    );
}
