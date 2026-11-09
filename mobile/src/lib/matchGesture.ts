export type MatchDecision = 'pass' | 'interest';

// Require a deliberate horizontal drag. Vertical scrolling and short flicks never decide.
export function matchDragDecision(dx: number, dy: number, cardWidth: number): MatchDecision | null {
  const threshold = Math.min(120, Math.max(72, cardWidth * 0.25));
  if (Math.abs(dx) < threshold || Math.abs(dx) < Math.abs(dy) * 1.5) return null;
  return dx > 0 ? 'interest' : 'pass';
}
