import { modals } from "@mantine/modals";

type ConfirmSettings = Parameters<typeof modals.openConfirmModal>[0];

/**
 * Opens a confirm dialog with focus on the button Enter should press: Cancel when the action
 * removes, deletes or acts as someone else (red or orange), so a stray Enter does nothing, and
 * the action itself otherwise. Left alone, Mantine focuses the close button.
 */
export function confirm(settings: ConfirmSettings) {
    const color = settings.confirmProps?.color;
    const risky = color === "red" || color === "orange";

    return modals.openConfirmModal({
        ...settings,
        cancelProps: { ...(risky && { "data-autofocus": true }), ...settings.cancelProps },
        confirmProps: { ...(!risky && { "data-autofocus": true }), ...settings.confirmProps },
    });
}
