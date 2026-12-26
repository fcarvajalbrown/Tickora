import argparse
import sys

import numpy as np


def even(points, faces, triangles):
    import pymeshlab

    meshes = pymeshlab.MeshSet(verbose=False)
    meshes.add_mesh(pymeshlab.Mesh(points, faces))
    for count in (max(40000, triangles * 3), triangles):
        meshes.meshing_decimation_quadric_edge_collapse(
            targetfacenum=count, qualitythr=1.0, preservenormal=True, preservetopology=True, planarquadric=True, planarweight=0.02
        )
    mesh = meshes.current_mesh()
    points, faces = mesh.vertex_matrix(), mesh.face_matrix()
    a, b, c = (points[faces[:, i]] for i in range(3))
    area = np.linalg.norm(np.cross(b - a, c - a), axis=1).sum() / 2
    length = (4 * area / (3**0.5 * triangles)) ** 0.5
    meshes.meshing_isotropic_explicit_remeshing(
        iterations=4,
        targetlen=pymeshlab.PureValue(length),
        featuredeg=80,
        checksurfdist=True,
        maxsurfdist=pymeshlab.PureValue(length * 0.3),
        collapseflag=False,
        splitflag=False,
    )
    mesh = meshes.current_mesh()
    return mesh.vertex_matrix(), mesh.face_matrix()


def quality(points, faces):
    a, b, c = (points[faces[:, i]] for i in range(3))
    sides = np.stack([np.linalg.norm(b - a, axis=1), np.linalg.norm(c - b, axis=1), np.linalg.norm(a - c, axis=1)])
    area = np.linalg.norm(np.cross(b - a, c - a), axis=1) / 2
    return 4 * np.sqrt(3) * area / (sides**2).sum(axis=0)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Bring a dense closed surface down to a triangle count with even triangles and no needles.")
    parser.add_argument("source")
    parser.add_argument("target")
    parser.add_argument("--triangles", type=int, required=True)
    args = parser.parse_args(argv)
    data = np.load(args.source)
    points, faces = data["points"], data["faces"]
    best = even(points, faces, args.triangles)
    score = quality(*best)
    print(f"remeshed to {len(best[1])} triangles, quality mean {score.mean():.2f}, worst {score.min():.2f}, below 0.3: {(score < 0.3).sum()}")
    np.savez(args.target, points=best[0], faces=best[1])
    return 0


if __name__ == "__main__":
    sys.exit(main())
