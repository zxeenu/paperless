import { useDebouncedCallback } from "@mantine/hooks";
import { type ChangeEvent, useState } from "react";

/**
 * A list's search box: what's typed shows at once, and `onSearch` runs 300ms after typing stops.
 * Spread it onto the `TextInput`; `value` is the unsent term, for filters changed meanwhile.
 */
export function useSearchField(initial: string, onSearch: (term: string) => void) {
    const [value, setValue] = useState(initial);
    const searchLater = useDebouncedCallback(onSearch, 300);

    return {
        value,
        onChange: (event: ChangeEvent<HTMLInputElement>) => {
            setValue(event.currentTarget.value);
            searchLater(event.currentTarget.value);
        },
    };
}
