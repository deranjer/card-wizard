## Install Studio

[Download the latest release](https://github.com/deranjer/card-wizard/releases/latest). Extract the entire archive so the sample files and companion tools stay together.

| Computer | Archive ending | Open |
| --- | --- | --- |
| Windows x64 | `windows-x86_64.zip` | `CardWizardStudio.exe` |
| Linux x64 | `linux-x86_64.tar.gz` | `card-wizard-studio` |
| Mac with Apple silicon | `macos-aarch64.zip` | `Card Wizard Studio.app` |
| Mac with Intel | `macos-x86_64.zip` | `Card Wizard Studio.app` |

The Mac packages are ad hoc signed test builds. Apple has not notarized them.

Studio uses **.cwstudio** projects. Keep your previous version of Card Wizard for legacy **.cwiz** files. Studio cannot open them.

## Make a working copy

1. Launch Studio. A starter game opens automatically. Press **F1** for help at any point.
2. Choose **File → Open Studio** and select **Wayfarers.cwstudio** in the extracted folder.
3. Press **Ctrl+Shift+S** and save a copy in your projects folder. Keep the original for comparison.

You can also drop one **.cwstudio** file onto the Studio window. If you have unsaved edits, choose **Save**, **Discard**, or **Cancel** before switching projects.

## Change one card

In **Cards**, drag the top edge of the panel to give the thumbnails more room. Adjust **Thumbnail size** to fit more cards or see details. **Reset** returns to 100%. Studio remembers this setting across projects. Printed dimensions stay the same.

Select **Places** and open the spreadsheet. Click a card ID, select its name cell and press **F2**. Type a new name and press **Enter**. Check the front in the preview.

The name belongs to one card. The layer that displays it belongs to a template. Before moving that layer, check the status bar to see how many cards share it. [Learn how to edit templates and import data](studio.md#design-and-data).

## Check the backs and print

1. Open **Review → Preflight**. Select any text overflow warning to find the affected box.
2. In **Proof**, choose **Both sides** and use the arrow keys to compare cards. Places uses two different backs.
3. Open **Print** and choose your paper size. On Letter or A4, the sample's ten copies occupy two sheets. Check the last card on the second sheet. Its back belongs in the opposite column.
4. Choose **Save PDF**. Print pages 1–2 at **Actual Size**, portrait, with **long-edge duplex**. Hold the sheet up to the light to check alignment before printing the rest.

For registration adjustments, see [Print and export](studio.md#review-and-production). Press **Ctrl+S** to save the project. [Recovery copies](studio.md#saving) are separate from your project file.
