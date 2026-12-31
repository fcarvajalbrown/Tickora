# Models from SketchUp

Tickora does not read `.skp` files. SketchUp writes a file that it does read.

1. In SketchUp choose *File > Export > 3D Model*, then *GLTF Binary File (\*.glb)*. SketchUp's help describes it: [working with glTF files](https://help.sketchup.com/en/sketchup/working-gltf-files).
2. Drop the `.glb` on the editor. On the 3D view it is placed; elsewhere it goes into `assets/meshes`.
3. If it lies on its side or has the wrong size, choose it in the Content Browser and set *Way up* and *One step is*. The choice is kept for that model, also when you export it again.

If your SketchUp has no GLB in that list, export OBJ and drop the `.obj`; its materials and pictures come with it when they lie beside it. If the file names its unit in a comment, Tickora follows it. If not, set *One step is* to the unit you chose while exporting.

These steps were written from SketchUp's help. Nobody has tried them here with a file from SketchUp yet.
