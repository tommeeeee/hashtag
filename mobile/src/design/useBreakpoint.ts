import {useWindowDimensions} from 'react-native';
import {Breakpoint, breakpoints} from './breakpoints';

export interface BreakpointState {
  breakpoint: Breakpoint;
  isMobile: boolean;
  isTablet: boolean;
  isDesktop: boolean;
  width: number;
  height: number;
}

export function calculateBreakpoint(width: number, height: number = 0): BreakpointState {
  const safeWidth = Number.isFinite(width) && width > 0 ? width : 0;
  const safeHeight = Number.isFinite(height) && height > 0 ? height : 0;

  let breakpoint: Breakpoint = 'sm';
  if (safeWidth >= breakpoints.xl) {
    breakpoint = 'xl';
  } else if (safeWidth >= breakpoints.lg) {
    breakpoint = 'lg';
  } else if (safeWidth >= breakpoints.md) {
    breakpoint = 'md';
  } else {
    breakpoint = 'sm';
  }

  const isMobile = safeWidth < breakpoints.md;
  const isTablet = safeWidth >= breakpoints.md && safeWidth < breakpoints.lg;
  const isDesktop = safeWidth >= breakpoints.lg;

  return {
    breakpoint,
    isMobile,
    isTablet,
    isDesktop,
    width: safeWidth,
    height: safeHeight,
  };
}

export function useBreakpoint(): BreakpointState {
  const {width, height} = useWindowDimensions();
  return calculateBreakpoint(width, height);
}
