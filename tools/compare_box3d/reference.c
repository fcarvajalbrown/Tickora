#include "box3d/box3d.h"
#include "box3d/collision.h"

#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum
{
	SUITE_DISTANCE = 1,
	SUITE_CAST = 2,
	SUITE_TOI = 3,
	SUITE_HULL = 4,
	SUITE_MANIFOLD = 5,
	SUITE_TRIANGLE = 6,
	SUITE_LEVEL = 7,
	SUITE_WORLD = 8,
};

enum
{
	KIND_SPHERE = 0,
	KIND_CAPSULE = 1,
	KIND_BOX = 2,
	KIND_CLOUD = 3,
	KIND_CYLINDER = 4,
	KIND_CONE = 5,
	KIND_ROCK = 6,
	KIND_SCALED_BOX = 7,
	KIND_TRANSFORMED = 8,
	KIND_GRID_MESH = 9,
	KIND_WAVE_MESH = 10,
	KIND_BOX_MESH = 11,
	KIND_MESH = 12,
	KIND_HEIGHT_FIELD = 13,
};

enum
{
	TRIANGLE_POINTS = 32,
};

typedef struct Shape
{
	int kind;
	b3Sphere sphere;
	b3Capsule capsule;
	b3BoxHull box;
	b3HullData* ownedHull;
	const b3HullData* hull;
	b3MeshData* mesh;
	b3HeightFieldData* field;
} Shape;

static char* s_text;
static char* s_cursor;
static FILE* s_out;

static int64_t Next( void )
{
	char* end;
	int64_t value = strtoll( s_cursor, &end, 10 );
	if ( end == s_cursor )
	{
		fprintf( stderr, "input ends too early\n" );
		exit( 3 );
	}
	s_cursor = end;
	return value;
}

static int NextInt( void )
{
	return (int)Next();
}

static bool NextFlag( void )
{
	return Next() != 0;
}

static b3Vec3 NextVector( void )
{
	b3Vec3 value;
	value.x = Next();
	value.y = Next();
	value.z = Next();
	return value;
}

static b3Quat NextTurn( void )
{
	b3Quat value;
	value.v = NextVector();
	value.s = Next();
	return value;
}

static b3Transform NextPlace( void )
{
	b3Transform value;
	value.p = NextVector();
	value.q = NextTurn();
	return value;
}

static void Put( int64_t value )
{
	fprintf( s_out, "%" PRId64 " ", value );
}

static void PutVector( b3Vec3 value )
{
	Put( value.x );
	Put( value.y );
	Put( value.z );
}

static void PutTurn( b3Quat value )
{
	PutVector( value.v );
	Put( value.s );
}

static void PutMatrix( b3Matrix3 value )
{
	PutVector( value.cx );
	PutVector( value.cy );
	PutVector( value.cz );
}

static void HashValue( uint64_t* hash, int64_t value )
{
	uint64_t bits = (uint64_t)value;
	for ( int i = 0; i < 8; ++i )
	{
		*hash = ( *hash ^ ( bits & 0xFF ) ) * 0x100000001b3ULL;
		bits >>= 8;
	}
}

static void HashVector( uint64_t* hash, b3Vec3 value )
{
	HashValue( hash, value.x );
	HashValue( hash, value.y );
	HashValue( hash, value.z );
}

static b3Vec3* NextPoints( int count )
{
	b3Vec3* points = malloc( sizeof( b3Vec3 ) * (size_t)( count > 0 ? count : 1 ) );
	for ( int i = 0; i < count; ++i )
	{
		points[i] = NextVector();
	}
	return points;
}

static void ReadShape( Shape* shape )
{
	memset( shape, 0, sizeof( Shape ) );
	shape->kind = NextInt();
	switch ( shape->kind )
	{
		case KIND_SPHERE:
			shape->sphere.center = NextVector();
			shape->sphere.radius = Next();
			break;

		case KIND_CAPSULE:
			shape->capsule.center1 = NextVector();
			shape->capsule.center2 = NextVector();
			shape->capsule.radius = Next();
			break;

		case KIND_BOX:
		{
			b3Vec3 half = NextVector();
			b3Transform place = NextPlace();
			shape->box = b3MakeTransformedBoxHull( half.x, half.y, half.z, place );
			shape->hull = &shape->box.base;
			break;
		}

		case KIND_CLOUD:
		{
			int count = NextInt();
			int most = NextInt();
			b3Vec3* points = NextPoints( count );
			shape->ownedHull = b3CreateHull( points, count, most );
			shape->hull = shape->ownedHull;
			free( points );
			break;
		}

		case KIND_CYLINDER:
		{
			b3Fixed height = Next();
			b3Fixed radius = Next();
			b3Fixed offset = Next();
			int sides = NextInt();
			shape->ownedHull = b3CreateCylinder( height, radius, offset, sides );
			shape->hull = shape->ownedHull;
			break;
		}

		case KIND_CONE:
		{
			b3Fixed height = Next();
			b3Fixed radius1 = Next();
			b3Fixed radius2 = Next();
			int slices = NextInt();
			shape->ownedHull = b3CreateCone( height, radius1, radius2, slices );
			shape->hull = shape->ownedHull;
			break;
		}

		case KIND_ROCK:
			shape->ownedHull = b3CreateRock( Next() );
			shape->hull = shape->ownedHull;
			break;

		case KIND_SCALED_BOX:
		{
			b3Vec3 half = NextVector();
			b3Transform place = NextPlace();
			b3Vec3 scale = NextVector();
			shape->box = b3MakeScaledBoxHull( half, place, scale );
			shape->hull = &shape->box.base;
			break;
		}

		case KIND_TRANSFORMED:
		{
			int count = NextInt();
			int most = NextInt();
			b3Vec3* points = NextPoints( count );
			b3Transform place = NextPlace();
			b3Vec3 scale = NextVector();
			b3HullData* original = b3CreateHull( points, count, most );
			free( points );
			if ( original != NULL )
			{
				shape->ownedHull = b3CloneAndTransformHull( original, place, scale );
				b3DestroyHull( original );
			}
			shape->hull = shape->ownedHull;
			break;
		}

		case KIND_GRID_MESH:
		{
			int xCount = NextInt();
			int zCount = NextInt();
			b3Fixed cell = Next();
			bool edges = NextFlag();
			shape->mesh = b3CreateGridMesh( xCount, zCount, cell, 1, edges );
			break;
		}

		case KIND_WAVE_MESH:
		{
			int xCount = NextInt();
			int zCount = NextInt();
			b3Fixed cell = Next();
			b3Fixed amplitude = Next();
			b3Fixed rows = Next();
			b3Fixed columns = Next();
			shape->mesh = b3CreateWaveMesh( xCount, zCount, cell, amplitude, rows, columns );
			break;
		}

		case KIND_BOX_MESH:
		{
			b3Vec3 center = NextVector();
			b3Vec3 extent = NextVector();
			bool edges = NextFlag();
			shape->mesh = b3CreateBoxMesh( center, extent, edges );
			break;
		}

		case KIND_MESH:
		{
			b3MeshDef def = { 0 };
			def.vertexCount = NextInt();
			def.triangleCount = NextInt();
			def.weldVertices = NextFlag();
			def.weldTolerance = Next();
			def.useMedianSplit = NextFlag();
			def.identifyEdges = NextFlag();
			def.stride = sizeof( b3Vec3 );
			def.vertices = NextPoints( def.vertexCount );
			def.indices = malloc( sizeof( int32_t ) * 3 * (size_t)def.triangleCount );
			for ( int i = 0; i < 3 * def.triangleCount; ++i )
			{
				def.indices[i] = (int32_t)Next();
			}
			shape->mesh = b3CreateMesh( &def, NULL, 0 );
			free( def.vertices );
			free( def.indices );
			break;
		}

		case KIND_HEIGHT_FIELD:
		{
			b3HeightFieldDef def = { 0 };
			def.countX = NextInt();
			def.countZ = NextInt();
			def.scale = NextVector();
			def.globalMinimumHeight = Next();
			def.globalMaximumHeight = Next();
			def.clockwiseWinding = NextFlag();
			int points = def.countX * def.countZ;
			int cells = ( def.countX - 1 ) * ( def.countZ - 1 );
			def.heights = malloc( sizeof( b3Fixed ) * (size_t)points );
			def.materialIndices = malloc( (size_t)cells );
			for ( int i = 0; i < points; ++i )
			{
				def.heights[i] = Next();
			}
			for ( int i = 0; i < cells; ++i )
			{
				def.materialIndices[i] = (uint8_t)Next();
			}
			shape->field = b3CreateHeightField( &def );
			free( def.heights );
			free( def.materialIndices );
			break;
		}

		default:
			fprintf( stderr, "unknown shape kind %d\n", shape->kind );
			exit( 3 );
	}
}

static void FreeShape( Shape* shape )
{
	if ( shape->ownedHull != NULL )
	{
		b3DestroyHull( shape->ownedHull );
	}
	if ( shape->mesh != NULL )
	{
		b3DestroyMesh( shape->mesh );
	}
	if ( shape->field != NULL )
	{
		b3DestroyHeightField( shape->field );
	}
}

static b3ShapeProxy NextProxy( void )
{
	b3ShapeProxy proxy;
	proxy.count = NextInt();
	proxy.radius = Next();
	proxy.points = NextPoints( proxy.count );
	return proxy;
}

static void PutCache( const b3SimplexCache* cache )
{
	Put( cache->metric );
	Put( cache->count );
	for ( int i = 0; i < 4; ++i )
	{
		Put( i < cache->count ? cache->indexA[i] : 0 );
	}
	for ( int i = 0; i < 4; ++i )
	{
		Put( i < cache->count ? cache->indexB[i] : 0 );
	}
}

static void RunDistance( void )
{
	b3DistanceInput input = { 0 };
	input.proxyA = NextProxy();
	input.proxyB = NextProxy();
	input.useRadii = NextFlag();
	b3SimplexCache cache = { 0 };
	for ( int i = 0; i < 2; ++i )
	{
		input.transform = NextPlace();
		b3DistanceOutput output = b3ShapeDistance( &input, &cache, NULL, 0 );
		PutVector( output.pointA );
		PutVector( output.pointB );
		PutVector( output.normal );
		Put( output.distance );
		Put( output.iterations );
		PutCache( &cache );
	}
	free( (void*)input.proxyA.points );
	free( (void*)input.proxyB.points );
}

static void RunCast( void )
{
	b3ShapeCastPairInput input = { 0 };
	input.proxyA = NextProxy();
	input.proxyB = NextProxy();
	input.transform = NextPlace();
	input.translationB = NextVector();
	input.maxFraction = Next();
	input.canEncroach = NextFlag();
	b3CastOutput output = b3ShapeCast( &input );
	Put( output.hit );
	Put( output.fraction );
	PutVector( output.normal );
	PutVector( output.point );
	Put( output.iterations );
	free( (void*)input.proxyA.points );
	free( (void*)input.proxyB.points );
}

static b3Sweep NextSweep( void )
{
	b3Sweep sweep;
	sweep.localCenter = NextVector();
	sweep.c1 = NextVector();
	sweep.c2 = NextVector();
	sweep.q1 = NextTurn();
	sweep.q2 = NextTurn();
	return sweep;
}

static void RunToi( void )
{
	b3TOIInput input = { 0 };
	input.proxyA = NextProxy();
	input.proxyB = NextProxy();
	input.sweepA = NextSweep();
	input.sweepB = NextSweep();
	input.maxFraction = Next();
	b3TOIOutput output = b3TimeOfImpact( &input );
	Put( output.state );
	Put( output.fraction );
	Put( output.distance );
	PutVector( output.point );
	PutVector( output.normal );
	Put( output.distanceIterations );
	Put( output.pushBackIterations );
	Put( output.rootIterations );
	Put( output.usedFallback );
	free( (void*)input.proxyA.points );
	free( (void*)input.proxyB.points );
}

static void RunHull( void )
{
	Shape shape;
	ReadShape( &shape );
	const b3HullData* hull = shape.hull;
	Put( hull != NULL );
	if ( hull != NULL )
	{
		Put( hull->vertexCount );
		Put( hull->edgeCount );
		Put( hull->faceCount );
		Put( hull->surfaceArea );
		Put( hull->volume );
		Put( hull->innerRadius );
		PutVector( hull->center );
		PutMatrix( hull->centralInertia );
		PutVector( hull->aabb.lowerBound );
		PutVector( hull->aabb.upperBound );
		for ( int i = 0; i < hull->vertexCount; ++i )
		{
			PutVector( b3GetHullPoints( hull )[i] );
			Put( b3GetHullVertices( hull )[i].edge );
		}
		for ( int i = 0; i < hull->edgeCount; ++i )
		{
			b3HullHalfEdge edge = b3GetHullEdges( hull )[i];
			Put( edge.next );
			Put( edge.twin );
			Put( edge.origin );
			Put( edge.face );
		}
		for ( int i = 0; i < hull->faceCount; ++i )
		{
			Put( b3GetHullFaces( hull )[i].edge );
			PutVector( b3GetHullPlanes( hull )[i].normal );
			Put( b3GetHullPlanes( hull )[i].offset );
		}
		b3MassData mass = b3ComputeHullMass( hull, B3_FIX( 1000.0 ) );
		Put( mass.mass );
		PutVector( mass.center );
		PutMatrix( mass.inertia );
		Put( (int64_t)hull->hash );
	}
	FreeShape( &shape );
}

static void PutPoints( const b3LocalManifold* manifold )
{
	for ( int i = 0; i < manifold->pointCount; ++i )
	{
		const b3LocalManifoldPoint* point = manifold->points + i;
		PutVector( point->point );
		Put( point->separation );
		Put( point->pair.owner1 );
		Put( point->pair.index1 );
		Put( point->pair.owner2 );
		Put( point->pair.index2 );
	}
}

static void PutSat( const b3SATCache* cache )
{
	Put( cache->separation );
	Put( cache->type );
	Put( cache->indexA );
	Put( cache->indexB );
}

static void RunManifold( void )
{
	Shape a;
	Shape b;
	ReadShape( &a );
	ReadShape( &b );
	b3Transform places[2];
	places[0] = NextPlace();
	places[1] = NextPlace();
	bool usable = ( a.kind <= KIND_CAPSULE || a.hull != NULL ) && ( b.kind <= KIND_CAPSULE || b.hull != NULL );
	Put( usable );
	b3SimplexCache simplex = { 0 };
	b3SATCache sat = { 0 };
	for ( int i = 0; usable && i < 2; ++i )
	{
		b3LocalManifoldPoint points[B3_MAX_MANIFOLD_POINTS] = { 0 };
		b3LocalManifold manifold = { 0 };
		manifold.points = points;
		int capacity = B3_MAX_MANIFOLD_POINTS;
		if ( a.kind == KIND_SPHERE )
		{
			b3CollideSpheres( &manifold, capacity, &a.sphere, &b.sphere, places[i] );
		}
		else if ( a.kind == KIND_CAPSULE && b.kind == KIND_SPHERE )
		{
			b3CollideCapsuleAndSphere( &manifold, capacity, &a.capsule, &b.sphere, places[i] );
		}
		else if ( a.kind == KIND_CAPSULE )
		{
			b3CollideCapsules( &manifold, capacity, &a.capsule, &b.capsule, places[i] );
		}
		else if ( b.kind == KIND_SPHERE )
		{
			b3CollideHullAndSphere( &manifold, capacity, a.hull, &b.sphere, places[i], &simplex );
		}
		else if ( b.kind == KIND_CAPSULE )
		{
			b3CollideHullAndCapsule( &manifold, capacity, a.hull, &b.capsule, places[i], &simplex );
		}
		else
		{
			b3CollideHulls( &manifold, capacity, a.hull, b.hull, places[i], &sat );
		}
		Put( manifold.pointCount );
		if ( manifold.pointCount > 0 )
		{
			PutVector( manifold.normal );
		}
		PutPoints( &manifold );
		PutCache( &simplex );
		PutSat( &sat );
	}
	FreeShape( &a );
	FreeShape( &b );
}

static void RunTriangle( void )
{
	Shape b;
	ReadShape( &b );
	int flags = NextInt();
	bool usable = b.kind <= KIND_CAPSULE || b.hull != NULL;
	Put( usable );
	b3SimplexCache simplex = { 0 };
	b3SATCache sat = { 0 };
	for ( int i = 0; i < 2; ++i )
	{
		b3Vec3 corners[3];
		corners[0] = NextVector();
		corners[1] = NextVector();
		corners[2] = NextVector();
		if ( usable == false )
		{
			continue;
		}
		b3LocalManifoldPoint points[TRIANGLE_POINTS] = { 0 };
		b3LocalManifold manifold = { 0 };
		manifold.points = points;
		int capacity = TRIANGLE_POINTS;
		if ( b.kind == KIND_SPHERE )
		{
			b3CollideTriangleAndSphere( &manifold, capacity, corners, &b.sphere );
		}
		else if ( b.kind == KIND_CAPSULE )
		{
			b3CollideTriangleAndCapsule( &manifold, capacity, corners, &b.capsule, &simplex );
		}
		else
		{
			b3CollideTriangleAndHull( &manifold, capacity, corners[0], corners[1], corners[2], flags, b.hull, &sat, true );
		}
		Put( manifold.pointCount );
		if ( manifold.pointCount > 0 )
		{
			PutVector( manifold.normal );
			PutVector( manifold.triangleNormal );
			Put( manifold.squaredDistance );
			Put( manifold.feature );
		}
		PutPoints( &manifold );
		PutCache( &simplex );
		PutSat( &sat );
	}
	FreeShape( &b );
}

static void RunLevel( void )
{
	Shape shape;
	ReadShape( &shape );
	if ( shape.mesh != NULL )
	{
		Put( 1 );
		Put( shape.mesh->vertexCount );
		Put( shape.mesh->triangleCount );
		Put( shape.mesh->nodeCount );
		Put( shape.mesh->treeHeight );
		Put( shape.mesh->degenerateCount );
		Put( shape.mesh->surfaceArea );
		Put( (int64_t)shape.mesh->hash );
	}
	else if ( shape.field != NULL )
	{
		Put( 2 );
		Put( shape.field->columnCount );
		Put( shape.field->rowCount );
		Put( shape.field->minHeight );
		Put( shape.field->maxHeight );
		Put( shape.field->heightScale );
		PutVector( shape.field->aabb.lowerBound );
		PutVector( shape.field->aabb.upperBound );
		Put( (int64_t)shape.field->hash );
	}
	else
	{
		Put( 0 );
	}
	FreeShape( &shape );
}

static void ReadJoint( b3WorldId world, const b3BodyId* bodies )
{
	int kind = NextInt();
	b3BodyId bodyA = bodies[NextInt()];
	b3BodyId bodyB = bodies[NextInt()];
	b3Transform frameA = NextPlace();
	b3Transform frameB = NextPlace();
	bool collide = NextFlag();

#define SET_BASE( def )                                                                                                          \
	def.base.bodyIdA = bodyA;                                                                                                    \
	def.base.bodyIdB = bodyB;                                                                                                    \
	def.base.localFrameA = frameA;                                                                                               \
	def.base.localFrameB = frameB;                                                                                               \
	def.base.collideConnected = collide

	switch ( kind )
	{
		case 0:
		{
			b3DistanceJointDef def = b3DefaultDistanceJointDef();
			SET_BASE( def );
			def.length = Next();
			def.enableSpring = NextFlag();
			def.lowerSpringForce = Next();
			def.upperSpringForce = Next();
			def.hertz = Next();
			def.dampingRatio = Next();
			def.enableLimit = NextFlag();
			def.minLength = Next();
			def.maxLength = Next();
			def.enableMotor = NextFlag();
			def.maxMotorForce = Next();
			def.motorSpeed = Next();
			b3CreateDistanceJoint( world, &def );
			break;
		}

		case 1:
		{
			b3MotorJointDef def = b3DefaultMotorJointDef();
			SET_BASE( def );
			def.linearVelocity = NextVector();
			def.maxVelocityForce = Next();
			def.angularVelocity = NextVector();
			def.maxVelocityTorque = Next();
			def.linearHertz = Next();
			def.linearDampingRatio = Next();
			def.maxSpringForce = Next();
			def.angularHertz = Next();
			def.angularDampingRatio = Next();
			def.maxSpringTorque = Next();
			b3CreateMotorJoint( world, &def );
			break;
		}

		case 2:
		{
			b3ParallelJointDef def = b3DefaultParallelJointDef();
			SET_BASE( def );
			def.hertz = Next();
			def.dampingRatio = Next();
			def.maxTorque = Next();
			b3CreateParallelJoint( world, &def );
			break;
		}

		case 3:
		{
			b3PrismaticJointDef def = b3DefaultPrismaticJointDef();
			SET_BASE( def );
			def.enableSpring = NextFlag();
			def.hertz = Next();
			def.dampingRatio = Next();
			def.targetTranslation = Next();
			def.enableLimit = NextFlag();
			def.lowerTranslation = Next();
			def.upperTranslation = Next();
			def.enableMotor = NextFlag();
			def.maxMotorForce = Next();
			def.motorSpeed = Next();
			b3CreatePrismaticJoint( world, &def );
			break;
		}

		case 4:
		{
			b3RevoluteJointDef def = b3DefaultRevoluteJointDef();
			SET_BASE( def );
			def.targetAngle = Next();
			def.enableSpring = NextFlag();
			def.hertz = Next();
			def.dampingRatio = Next();
			def.enableLimit = NextFlag();
			def.lowerAngle = Next();
			def.upperAngle = Next();
			def.enableMotor = NextFlag();
			def.maxMotorTorque = Next();
			def.motorSpeed = Next();
			b3CreateRevoluteJoint( world, &def );
			break;
		}

		case 5:
		{
			b3SphericalJointDef def = b3DefaultSphericalJointDef();
			SET_BASE( def );
			def.enableSpring = NextFlag();
			def.hertz = Next();
			def.dampingRatio = Next();
			def.targetRotation = NextTurn();
			def.enableConeLimit = NextFlag();
			def.coneAngle = Next();
			def.enableTwistLimit = NextFlag();
			def.lowerTwistAngle = Next();
			def.upperTwistAngle = Next();
			def.enableMotor = NextFlag();
			def.maxMotorTorque = Next();
			def.motorVelocity = NextVector();
			b3CreateSphericalJoint( world, &def );
			break;
		}

		case 6:
		{
			b3WeldJointDef def = b3DefaultWeldJointDef();
			SET_BASE( def );
			def.linearHertz = Next();
			def.angularHertz = Next();
			def.linearDampingRatio = Next();
			def.angularDampingRatio = Next();
			b3CreateWeldJoint( world, &def );
			break;
		}

		case 7:
		{
			b3FilterJointDef def = b3DefaultFilterJointDef();
			SET_BASE( def );
			b3CreateFilterJoint( world, &def );
			break;
		}

		default:
			fprintf( stderr, "unknown joint kind %d\n", kind );
			exit( 3 );
	}
}

static uint64_t HashWorld( const b3BodyId* bodies, int count )
{
	uint64_t hash = 0xcbf29ce484222325ULL;
	for ( int i = 0; i < count; ++i )
	{
		HashVector( &hash, b3Body_GetPosition( bodies[i] ) );
		b3Quat turn = b3Body_GetRotation( bodies[i] );
		HashVector( &hash, turn.v );
		HashValue( &hash, turn.s );
		HashVector( &hash, b3Body_GetLinearVelocity( bodies[i] ) );
		HashVector( &hash, b3Body_GetAngularVelocity( bodies[i] ) );
		HashValue( &hash, b3Body_IsAwake( bodies[i] ) );
	}
	return hash;
}

static void PutWorld( const b3BodyId* bodies, int count )
{
	for ( int i = 0; i < count; ++i )
	{
		b3MassData mass = b3Body_GetMassData( bodies[i] );
		Put( mass.mass );
		PutVector( mass.center );
		PutMatrix( mass.inertia );
		PutVector( b3Body_GetPosition( bodies[i] ) );
		PutTurn( b3Body_GetRotation( bodies[i] ) );
		PutVector( b3Body_GetLinearVelocity( bodies[i] ) );
		PutVector( b3Body_GetAngularVelocity( bodies[i] ) );
		Put( b3Body_IsAwake( bodies[i] ) );
	}
}

static void PutContacts( const b3BodyId* bodies, int count )
{
	b3ContactData* contacts = malloc( sizeof( b3ContactData ) * 1024 );
	for ( int i = 0; i < count; ++i )
	{
		int contactCount = b3Body_GetContactData( bodies[i], contacts, 1024 );
		for ( int j = 0; j < contactCount; ++j )
		{
			for ( int k = 0; k < contacts[j].manifoldCount; ++k )
			{
				const b3Manifold* manifold = contacts[j].manifolds + k;
				for ( int m = 0; m < manifold->pointCount; ++m )
				{
					const b3ManifoldPoint* point = manifold->points + m;
					Put( i );
					Put( contacts[j].shapeIdA.index1 );
					Put( contacts[j].shapeIdB.index1 );
					Put( k );
					PutVector( manifold->normal );
					PutVector( manifold->frictionImpulse );
					PutVector( manifold->rollingImpulse );
					Put( manifold->twistImpulse );
					PutVector( point->anchorA );
					PutVector( point->anchorB );
					Put( point->separation );
					Put( point->normalImpulse );
					Put( point->featureId );
					Put( point->triangleIndex );
				}
			}
		}
	}
	free( contacts );
}

static void RunWorld( void )
{
	int traceTick = NextInt();
	b3WorldDef worldDef = b3DefaultWorldDef();
	worldDef.workerCount = 1;
	worldDef.gravity = NextVector();
	worldDef.enableSleep = NextFlag();
	worldDef.enableContinuous = NextFlag();
	worldDef.enableRestitutionPropagation = NextFlag();
	bool warm = NextFlag();
	b3Fixed timeStep = Next();
	int subSteps = NextInt();
	int ticks = NextInt();
	int bodyCount = NextInt();
	int shapeCount = NextInt();
	int jointCount = NextInt();

	b3WorldId world = b3CreateWorld( &worldDef );
	b3World_EnableWarmStarting( world, warm );
	b3BodyId* bodies = malloc( sizeof( b3BodyId ) * (size_t)bodyCount );
	for ( int i = 0; i < bodyCount; ++i )
	{
		b3BodyDef def = b3DefaultBodyDef();
		def.type = (b3BodyType)NextInt();
		def.position = NextVector();
		def.rotation = NextTurn();
		def.linearVelocity = NextVector();
		def.angularVelocity = NextVector();
		def.linearDamping = Next();
		def.angularDamping = Next();
		def.isBullet = NextFlag();
		bodies[i] = b3CreateBody( world, &def );
	}

	Shape* shapes = malloc( sizeof( Shape ) * (size_t)shapeCount );
	for ( int i = 0; i < shapeCount; ++i )
	{
		b3BodyId body = bodies[NextInt()];
		b3ShapeDef def = b3DefaultShapeDef();
		def.density = Next();
		def.baseMaterial.friction = Next();
		def.baseMaterial.restitution = Next();
		def.baseMaterial.rollingResistance = Next();
		def.baseMaterial.tangentVelocity = NextVector();
		b3Vec3 one = { B3_FIX( 1.0 ), B3_FIX( 1.0 ), B3_FIX( 1.0 ) };
		Shape* shape = shapes + i;
		ReadShape( shape );
		if ( shape->kind == KIND_SPHERE )
		{
			b3CreateSphereShape( body, &def, &shape->sphere );
		}
		else if ( shape->kind == KIND_CAPSULE )
		{
			b3CreateCapsuleShape( body, &def, &shape->capsule );
		}
		else if ( shape->hull != NULL )
		{
			b3CreateHullShape( body, &def, shape->hull );
		}
		else if ( shape->mesh != NULL )
		{
			b3CreateMeshShape( body, &def, shape->mesh, one );
		}
		else if ( shape->field != NULL )
		{
			b3CreateHeightFieldShape( body, &def, shape->field );
		}
	}

	for ( int i = 0; i < jointCount; ++i )
	{
		ReadJoint( world, bodies );
	}

	if ( traceTick < 0 )
	{
		uint64_t setup = 0xcbf29ce484222325ULL;
		for ( int i = 0; i < bodyCount; ++i )
		{
			b3MassData mass = b3Body_GetMassData( bodies[i] );
			HashValue( &setup, mass.mass );
			HashVector( &setup, mass.center );
			HashVector( &setup, mass.inertia.cx );
			HashVector( &setup, mass.inertia.cy );
			HashVector( &setup, mass.inertia.cz );
		}
		Put( (int64_t)setup );
	}
	for ( int tick = 0; tick < ticks; ++tick )
	{
		if ( tick == traceTick )
		{
			break;
		}
		b3World_Step( world, timeStep, subSteps );
		if ( traceTick < 0 )
		{
			Put( (int64_t)HashWorld( bodies, bodyCount ) );
		}
	}
	PutWorld( bodies, bodyCount );
	if ( traceTick >= 0 )
	{
		PutContacts( bodies, bodyCount );
	}

	b3DestroyWorld( world );
	for ( int i = 0; i < shapeCount; ++i )
	{
		FreeShape( shapes + i );
	}
	free( shapes );
	free( bodies );
}

static char* ReadFile( const char* path )
{
	FILE* file = fopen( path, "rb" );
	if ( file == NULL )
	{
		fprintf( stderr, "cannot read %s\n", path );
		exit( 3 );
	}
	fseek( file, 0, SEEK_END );
	long size = ftell( file );
	fseek( file, 0, SEEK_SET );
	char* text = malloc( (size_t)size + 1 );
	size_t read = fread( text, 1, (size_t)size, file );
	text[read] = 0;
	fclose( file );
	return text;
}

int main( int argc, char** argv )
{
	if ( argc != 3 )
	{
		fprintf( stderr, "usage: reference <cases> <results>\n" );
		return 2;
	}
	setvbuf( stdout, NULL, _IONBF, 0 );
	s_text = ReadFile( argv[1] );
	s_cursor = s_text;
	s_out = fopen( argv[2], "wb" );
	if ( s_out == NULL )
	{
		fprintf( stderr, "cannot write %s\n", argv[2] );
		return 3;
	}
	int count = NextInt();
	for ( int i = 0; i < count; ++i )
	{
		int suite = NextInt();
		switch ( suite )
		{
			case SUITE_DISTANCE:
				RunDistance();
				break;
			case SUITE_CAST:
				RunCast();
				break;
			case SUITE_TOI:
				RunToi();
				break;
			case SUITE_HULL:
				RunHull();
				break;
			case SUITE_MANIFOLD:
				RunManifold();
				break;
			case SUITE_TRIANGLE:
				RunTriangle();
				break;
			case SUITE_LEVEL:
				RunLevel();
				break;
			case SUITE_WORLD:
				RunWorld();
				break;
			default:
				fprintf( stderr, "unknown suite %d\n", suite );
				return 3;
		}
		fputc( '\n', s_out );
		fflush( s_out );
	}
	fclose( s_out );
	free( s_text );
	return 0;
}
