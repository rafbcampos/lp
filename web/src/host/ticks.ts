export async function tickOnceOpen<Port>(
  opening: Promise<Port>,
  repeat: (run: () => void) => void,
  tick: (port: Port) => void,
): Promise<void> {
  const port = await opening;
  repeat(() => {
    tick(port);
  });
}
