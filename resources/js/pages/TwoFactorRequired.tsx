import { router } from "@inertiajs/react";
import { Box, Button, Container, Stack, Text, Title } from "@mantine/core";
import { IconLogout, IconShieldLock } from "@tabler/icons-react";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import { Card, PasswordAction, SetupSteps } from "@/components/TwoFactorSetup";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["TwoFactorPageProps"];

/**
 * Setting up two-factor sign-in for someone who must have it before anything else, so it stands
 * alone, without the app's sidebar: nothing there opens until it's done. Once it's on, they're on
 * the settings page with their recovery codes.
 */
export default function TwoFactorRequired({ setup }: PageProps) {
    return (
        <>
            <Box pos="absolute" top="var(--mantine-spacing-md)" left="var(--mantine-spacing-md)">
                <Button
                    variant="subtle"
                    color="gray"
                    size="sm"
                    leftSection={<IconLogout size={16} />}
                    onClick={() => router.post("/logout")}
                >
                    Sign out
                </Button>
            </Box>

            <Box pos="absolute" top="var(--mantine-spacing-md)" right="var(--mantine-spacing-md)">
                <ColorSchemeToggle />
            </Box>

            <Container size={520} my="xl">
                <Stack gap="lg">
                    <Stack align="center" gap="xs">
                        <IconShieldLock size={40} stroke={1.5} />
                        <Title order={2} ta="center">
                            Set up two-factor sign-in
                        </Title>
                        <Text c="dimmed" size="sm" ta="center">
                            You need two-factor sign-in here: signing in will ask for a code from an
                            app on your phone as well as your password, so a stolen password isn't
                            enough. Set it up to carry on; it takes a minute.
                        </Text>
                    </Stack>

                    {setup ? (
                        <>
                            <SetupSteps setup={setup} />
                            <Card title="Start again">
                                <PasswordAction
                                    method="delete"
                                    url="/settings/two-factor"
                                    label="Cancel setup"
                                    color="gray"
                                />
                            </Card>
                        </>
                    ) : (
                        <Card title="Confirm it's you">
                            <Text size="sm">Enter your password to begin.</Text>
                            <PasswordAction
                                method="post"
                                url="/settings/two-factor"
                                label="Begin"
                            />
                        </Card>
                    )}
                </Stack>
            </Container>
        </>
    );
}
