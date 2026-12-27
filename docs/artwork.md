## Add artwork to one card

Open **Wayfarers.cwstudio**, select **Places** and choose a card. Click **Card data** in the top toolbar, then open **Library → Images** below the canvas. If the panel is hidden, restore it from **Layout**.

Choose **Import images** and select one or more files. Check that the toolbar says **Set card artwork**, then click the illustration you want. A layer that uses the card’s Artwork field will display the new image. Select another card to verify its illustration stayed the same.

## Use one image across a template

Select an editable image layer on the canvas. The Library now says **Apply to template image**. Choosing a thumbnail sets a fixed image on that shared layer and removes its field binding. This works well for a common logo. To vary the artwork again, choose an image field as the layer source.

## Find and replace images

- Click a **uses** count to see which cards and template layers refer to an image. Check these references before using **Replace everywhere**.
- Use **Filter → Used in this deck** to narrow the grid. **Unused** finds images with no references.
- **Reload** refreshes linked files from this session. If you moved the source folder, choose **Relink** and check the filename matches before applying them.

## Remove an imported image

In **Library → Images**, select **Unused** and click the trash icon beneath an image, or right-click the thumbnail and choose **Remove from library**. The source file stays on disk. Press **Ctrl+Z** to undo removal.

If the trash icon is disabled, click the use count and change each reference first. Built-in images stay in the library.

Save the **.cwstudio** project to keep embedded artwork. The Excel workbook carries data and references. It cannot restore the image files by itself.
