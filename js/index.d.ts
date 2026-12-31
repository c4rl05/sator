/**
 * A box of points centered on the origin, as X Y Z for each point.
 * X changes fastest, then Y, then Z.
 * @param count Points along each axis. A grid can have up to 256 MiB of positions.
 * @param spacing Distance between points along each axis. The default is 1.
 * @throws RangeError when an argument is not valid.
 */
export function grid(
  count: readonly [number, number, number],
  spacing?: readonly [number, number, number]
): Float32Array
