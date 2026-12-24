/**
 * VOLTRIX design tokens — Linear-style precision dark UI.
 *
 * Darkness is the native medium: near-black canvas, luminance-stacked
 * surfaces (deeper = darker), whisper-thin semi-transparent white borders,
 * a single indigo-violet accent, and grayscale everywhere else.
 * No solid borders, no decorative shadows on cards — elevation comes from
 * background luminance steps and 1px translucent rims.
 */
import {Platform, TextStyle, ViewStyle} from 'react-native';

export const colors = {
  // VOLTRIX Obsidian: deep blue-black canvas with cool glass surfaces.
  bg: '#070A10',
  panel: '#0B111A',
  surface: '#111A26',
  surface2: '#1C2938',
  card: 'rgba(177,205,235,0.045)',
  cardHover: 'rgba(177,205,235,0.075)',
  cardInset: 'rgba(177,205,235,0.055)',

  // Fine glass edges; avoid heavy boxed-in borders.
  border: 'rgba(190,215,245,0.12)',
  borderSubtle: 'rgba(190,215,245,0.07)',
  borderSolid: '#263447',

  // Cool mint signal accent, reserved for active controls and live telemetry.
  accent: '#3CBFAE',
  accentBright: '#83F0DB',
  accentHover: '#A5F8E8',
  accentSoft: 'rgba(87,220,194,0.16)',
  accentSofter: 'rgba(87,220,194,0.09)',
  accentGlow: 'rgba(87,220,194,0.34)',

  green: '#27C58A',
  greenSoft: 'rgba(39,197,138,0.16)',
  emerald: '#56D6A7',
  red: '#F06F78',
  redSoft: 'rgba(240,111,120,0.15)',

  text: '#F1F6FC',
  text2: '#C4D0DE',
  text3: '#8494A8',
  text4: '#5D6C7E',
  white: '#FFFFFF',
} as const;

export const radii = {
  micro: 2, // inline badges, tags
  xs: 4, // small containers
  sm: 6, // buttons, inputs
  md: 8, // cards
  lg: 12, // panels, featured cards
  xl: 16, // hero cards, sheets
  panel: 22, // large panels
  pill: 999, // chips, pills, tab bar
} as const;

/** 8px-grid spacing scale (with Linear's 7/11 optical micro-steps). */
export const space = {
  xs: 4,
  sm: 8,
  md: 12,
  lg: 16,
  xl: 20,
  xxl: 24,
  gutter: 20, // page side padding
} as const;

/** Type ramp — Inter system: 400 read / 500 emphasize / 600 announce. */
export const type = {
  display: {
    fontSize: 40,
    lineHeight: 44,
    fontWeight: '600',
    letterSpacing: -1.05,
    color: colors.text,
  } as TextStyle,
  h1: {
    fontSize: 26,
    lineHeight: 32,
    fontWeight: '600',
    letterSpacing: -0.6,
    color: colors.text,
  } as TextStyle,
  h2: {
    fontSize: 19,
    lineHeight: 25,
    fontWeight: '600',
    letterSpacing: -0.25,
    color: colors.text,
  } as TextStyle,
  body: {
    fontSize: 14.5,
    lineHeight: 21,
    fontWeight: '400',
    letterSpacing: -0.1,
    color: colors.text2,
  } as TextStyle,
  small: {
    fontSize: 12.5,
    lineHeight: 17,
    fontWeight: '400',
    letterSpacing: -0.1,
    color: colors.text3,
  } as TextStyle,
  /** Uppercase micro-label — section headers, stat captions. */
  label: {
    fontSize: 10.5,
    fontWeight: '600',
    letterSpacing: 0.9,
    color: colors.text4,
    textTransform: 'uppercase',
  } as TextStyle,
} as const;

export const font = {
  /** Monospace face for the daemon log box. */
  mono: Platform.select({ios: 'Menlo', android: 'monospace', default: 'monospace'}),
} as const;

/**
 * Shadow recipes. Cards intentionally have NONE (Linear stacks elevation
 * through luminance + rims); these are for genuinely floating chrome.
 */
export const shadow = {
  /** Floating tab bar / sheets — lifts off the canvas. */
  float: {
    elevation: 12,
    shadowColor: '#000000',
    shadowOpacity: 0.45,
    shadowRadius: 20,
    shadowOffset: {width: 0, height: 10},
  } as ViewStyle,
  /** Hero card — one soft anchor under the surface. */
  hero: {
    elevation: 6,
    shadowColor: '#000000',
    shadowOpacity: 0.35,
    shadowRadius: 14,
    shadowOffset: {width: 0, height: 6},
  } as ViewStyle,
} as const;

/** Grouping helper: flat map of section/page paddings so spacing stays uniform. */
export const layout = {
  pagePadH: space.gutter,
  sectionGap: 22,
  cardPad: 16,
} as const;
