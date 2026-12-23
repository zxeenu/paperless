import { useEchoPresence } from "@laravel/echo-react";
import { useEffect, useState } from "react";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";

/** How long to wait for the server's verdict before letting the user try again. */
const PROCESSING_TIMEOUT_MS = 30_000;

type UploadState = "idle" | "uploading" | "processing";

interface ProcessedUploadOptions {
    /** The broadcast that says the server has checked the file, such as `.LogoProcessed`. */
    event: string;
    /** Checks the file and sends it to storage, throwing an `Error` with a message to show. */
    send: (file: File) => Promise<void>;
    /** Shown when `send` throws something without a message. */
    failed: string;
    onSaved: () => void;
    /** Shown when the server turns the file away without saying why. */
    rejected: string;
    /** Shown when no verdict has come by the timeout; the listener keeps waiting. */
    stillChecking: string;
}

/** Hears when the server has checked an uploaded file. */
function ProcessedListener({
    userId,
    event,
    onProcessed,
}: {
    userId: string;
    event: string;
    onProcessed: (saved: boolean, reason: string | null) => void;
}) {
    useEchoPresence<{ saved: boolean; reason: string | null }>(
        `users.${userId}`,
        event,
        (message) => onProcessed(message.saved, message.reason),
    );

    return null;
}

/**
 * An upload the server checks after it lands in storage: sending, then waiting for the verdict
 * it broadcasts. Render `listener` so the verdict is heard.
 */
export function useProcessedUpload({
    event,
    send,
    failed,
    onSaved,
    rejected,
    stillChecking,
}: ProcessedUploadOptions) {
    const { user_id: userId } = useSharedPageProps();
    const [state, setState] = useState<UploadState>("idle");
    const [error, setError] = useState<string | null>(null);
    const [notice, setNotice] = useState<string | null>(null);

    useEffect(() => {
        if (state !== "processing") return;

        const timer = window.setTimeout(() => {
            setState("idle");
            setNotice(stillChecking);
        }, PROCESSING_TIMEOUT_MS);

        return () => window.clearTimeout(timer);
    }, [state, stillChecking]);

    async function start(file: File) {
        setState("uploading");
        setError(null);
        setNotice(null);

        try {
            await send(file);
            setState("processing");
        } catch (caught) {
            setState("idle");
            setError(caught instanceof Error ? caught.message : failed);
        }
    }

    function processed(saved: boolean, reason: string | null) {
        setState("idle");
        setNotice(null);

        // A rejection arrives as an error notification too; the text keeps it in view.
        if (saved) onSaved();
        else setError(reason ?? rejected);
    }

    const listener = userId ? (
        <ProcessedListener userId={userId} event={event} onProcessed={processed} />
    ) : null;

    return { state, error, notice, setError, start, listener };
}
