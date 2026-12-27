import { Zoom } from './zoom';

// Coordinates use a 720 × 480 view of the original 1440 × 960 Studio captures.
// Each marker supplies a control rectangle, badge center and matching caption.
type Mark = [number, number, number, number, number, number, string];
type Shot = { view: [number, number, number, number]; alt: string; marks: Mark[] };

const shots = {
  workspace: {
    view: [0, 0, 720, 480], alt: 'The Places deck with the Sunpass title selected.',
    marks: [
      [2, 39, 114, 19, 132, 59, 'Choose Places from the deck picker.'],
      [2, 79, 114, 19, 132, 89, 'Select Title to edit the text layer on the canvas.'],
      [583, 50, 135, 31, 567, 65, 'Check the Inspector. Four cards share the Landmark design.'],
      [649, 2, 69, 19, 633, 13, 'Open Review deck to proof and print.'],
    ],
  },
  duplicate: {
    view: [0, 23, 433, 238], alt: 'Custom 2 in template preview, with zero assigned cards.',
    marks: [
      [2, 236, 76, 19, 94, 246, 'Duplicate design creates an independent template.'],
      [212, 48, 73, 19, 248, 82, 'Choose which card to preview with the copy.'],
      [286, 48, 55, 19, 315, 82, 'Assign to card changes the selected face to use the copy.'],
    ],
  },
  sheet: {
    view: [0, 304, 490, 159], alt: 'Spreadsheet for Places, with Sunpass in the first row.',
    marks: [
      [44, 328, 63, 18, 74, 316, 'Open Spreadsheet to edit card values.'],
      [194, 351, 49, 18, 218, 336, 'Columns adds fields to the active deck.'],
      [244, 351, 30, 18, 266, 336, 'Excel opens import and export options.'],
      [115, 371, 38, 32, 131, 354, 'Copies sets print quantity. Sunpass prints five times.'],
    ],
  },
  images: {
    view: [0, 322, 500, 142], alt: 'Library image grid for the six Places illustrations.',
    marks: [
      [107, 350, 45, 19, 129, 335, 'Open Library and select Images.'],
      [244, 373, 77, 18, 304, 356, 'Import images adds files to the project.'],
      [352, 373, 73, 18, 389, 356, 'Check the target before clicking artwork. Here it affects one card.'],
    ],
  },
  typography: {
    view: [0, 322, 330, 108], alt: 'Fonts library showing the import button for Places.',
    marks: [
      [107, 350, 46, 19, 130, 336, 'Open the Library for the active deck.'],
      [37, 373, 30, 18, 49, 354, 'Switch from Images to Fonts.'],
      [177, 373, 71, 18, 213, 355, 'Choose Import fonts to embed a typeface.'],
    ],
  },
  autosave: {
    view: [90, 0, 300, 167], alt: 'File menu with recovery copies enabled every 60 seconds.',
    marks: [
      [108, 54, 143, 18, 267, 63, 'Recover autosave opens a saved snapshot.'],
      [108, 111, 143, 18, 224, 96, 'Autosave opens the recovery settings.'],
      [255, 111, 114, 34, 312, 96, 'Enable recovery copies and adjust the interval.'],
    ],
  },
  file: {
    view: [70, 0, 277, 205], alt: 'File menu before connecting Studio to Codex.',
    marks: [
      [105, 2, 44, 17, 92, 12, 'Open File in the window you want to control.'],
      [108, 162, 143, 19, 266, 171, 'Enable MCP live editing connects this window.'],
    ],
  },
  review: {
    view: [0, 0, 580, 222], alt: 'Review gallery showing all six unique Places cards.',
    marks: [
      [218, 25, 38, 19, 239, 12, 'Preflight lists potential problems before export.'],
      [120, 25, 29, 19, 133, 12, 'Proof shows the selected card in detail.'],
      [150, 25, 28, 19, 165, 12, 'Print lays out sheets using copy counts.'],
    ],
  },
  both: {
    view: [0, 0, 640, 460], alt: 'Proof of Sunpass next to its dark Wayfarers back.',
    marks: [
      [120, 25, 29, 19, 134, 12, 'Open Proof for the selected card.'],
      [59, 48, 43, 19, 44, 57, 'Both sides keeps the faces at the same zoom.'],
      [58, 71, 29, 19, 73, 104, 'Use Next to check the back assigned to each card.'],
    ],
  },
  print: {
    view: [0, 0, 480, 228], alt: 'Print controls with A4 selected and ten copies across two sheets.',
    marks: [
      [2, 71, 53, 18, 69, 63, 'Choose Letter or A4 to match your paper.'],
      [40, 105, 191, 18, 215, 91, 'Check sheet count, copies and total PDF pages.'],
      [282, 105, 49, 18, 346, 114, 'Save PDF exports the active deck.'],
    ],
  },
  setup: {
    view: [0, 43, 340, 252], alt: 'Page setup menu showing the two duplex correction values in millimeters.',
    marks: [
      [56, 89, 67, 17, 137, 96, 'Generate a Calibration PDF for your printer.'],
      [2, 89, 53, 17, 29, 60, 'Open Page setup to adjust the back.'],
      [5, 230, 131, 36, 150, 248, 'Enter Back X and Back Y in millimeters.'],
    ],
  },
} satisfies Record<string, Shot>;

export function Screenshot({ name }: { name: keyof typeof shots }) {
  const { view, alt, marks } = shots[name];
  return (
    <figure className="studio-shot not-prose">
      <Zoom label={alt} width={view[2] * 2}>
        <svg role="img" aria-label={alt} viewBox={view.join(' ')} width="100%">
          <image href={`/card-wizard/screenshots/${name}.png`} width="720" height="480" />
          {marks.map(([x, y, width, height, cx, cy], i) => (
            <g key={i}>
              <rect {...{ x, y, width, height }} rx="3" fill="none" stroke="#09181b" strokeWidth="3.5" />
              <rect {...{ x, y, width, height }} rx="3" fill="none" stroke="#62f4d9" strokeWidth="1.8" />
              <circle cx={cx} cy={cy} r="10" stroke="#09181b" strokeWidth="1.5" fill="#62f4d9" />
              <text x={cx} y={cy + 4} textAnchor="middle" fontSize="12" fontWeight="800" fill="#09181b">{i + 1}</text>
            </g>
          ))}
        </svg>
      </Zoom>
      <figcaption><ol>{marks.map(mark => <li key={mark[6]}>{mark[6]}</li>)}</ol></figcaption>
    </figure>
  );
}
