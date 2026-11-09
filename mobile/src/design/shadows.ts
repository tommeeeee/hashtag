import {Platform} from 'react-native';

export const brutalShadow = Platform.select({
  web: {
    boxShadow: '0 10px 36px rgba(40, 38, 35, 0.05)',
  } as Record<string, unknown>,
  default: {
    shadowColor: '#282623',
    shadowOffset: {width: 0, height: 6},
    shadowOpacity: 0.05,
    shadowRadius: 20,
    elevation: 2,
  },
});

export const brutalShadowSm = Platform.select({
  web: {
    boxShadow: '0 2px 10px rgba(40, 38, 35, 0.035)',
  } as Record<string, unknown>,
  default: {
    shadowColor: '#282623',
    shadowOffset: {width: 0, height: 2},
    shadowOpacity: 0.04,
    shadowRadius: 6,
    elevation: 1,
  },
});
