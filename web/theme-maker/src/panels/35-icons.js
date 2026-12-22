// The app's icons in words and in pictures: maker.js's, which the layout page's lists use too.
(function (root) {
  'use strict';
  const panels = root.YoumoPanels;
  const M = root.YoumoMaker;
  panels.iconLabel = M.iconLabel;
  panels.iconPicture = M.iconPicture;
})(typeof window !== 'undefined' ? window : globalThis);
