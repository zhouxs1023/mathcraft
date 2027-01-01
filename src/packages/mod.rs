//! Unified package registry.
//!
//! Maple-style packages that have a real evaluator live here as submodules and
//! register themselves in `PACKAGES`.  [`crate::symbolic::calculus::command`]
//! and [`crate::symbolic::pipeline`] consult the registry instead of
//! maintaining their own duplicated command-name lists.

pub mod algcurves;
pub mod asymptotics;
pub mod audio_tools;
pub mod automatic_differentiation;
pub mod bem;
pub mod boolean_networks;
pub mod chemistry;
pub mod combinatorial;
pub mod conformal;
pub mod data_export;
pub mod data_import;
pub mod json_tools;
pub mod knot_theory;
pub mod data_sets;
pub mod detools;
pub mod dynamic_systems;
pub mod differential_geometry;
pub mod differential_operators;
pub mod finance;
pub mod fractals;
pub mod geometry;
pub mod global_optimization;
pub mod graph_theory;
pub mod grassmann;
pub mod group_theory;
pub mod hopf_algebras;
pub mod image_tools;
pub mod interval;
pub mod integration_tools;
pub mod integer_relations;
pub mod inttrans;
pub mod lie_algebras;
pub mod library_tools;
pub mod linear_algebra;
pub mod list_tools;
pub mod logic;
pub mod lretools;
pub mod magma;
pub mod numerical_analysis;
pub mod number_theory;
pub mod orthopoly;
pub mod orthogonal_polynomials;
pub mod parallel_tools;
pub mod padic;
pub mod parametric_problems;
pub mod pdetools;
pub mod polyhedral_sets;
pub mod powseries;
pub mod rational_normal_forms;
pub mod robust_control;
pub mod scientific_constants;
pub mod scheduling;
pub mod signal_processing;
pub mod spatial_graphs;
pub mod string_tools;
pub mod tda;
pub mod time_series;
pub mod test_suite;
pub mod thermophysical_data;
pub mod tolerances;
pub mod units;
pub mod variational_calculus;
pub mod vector_calculus;
pub mod wavelets;
pub mod xml_tools;

use crate::symbolic::pipeline::Term;

/// A registered package: its name, the unqualified command names it owns, and
/// its dispatcher.
///
/// The dispatcher receives `(name, children)` exactly as
/// [`crate::symbolic::calculus::command`] does.  It must return `None` for
/// names it does not own.  When `name` is the package name itself, the call is
/// the package-qualified form `Package[Command](args)`, lowered by the parser
/// to `Call("Package", [Var(Command), args...])`.
pub struct Package {
    /// Package name as it appears in a `Package[Command](...)` call.
    pub name: &'static str,
    /// Unqualified command names owned by this package.
    pub commands: &'static [&'static str],
    /// Dispatcher: `(name, children)` → `Option<Term>`, same contract as
    /// [`crate::symbolic::calculus::command`].
    pub eval: fn(&str, &[Term]) -> Option<Term>,
}

/// The commands shared by the modern `NumberTheory` package and its
/// deprecated lowercase `numtheory` spelling.
const NUMBER_THEORY_COMMANDS: &[&str] = &[
    "bigomega",
    "cfracpol",
    "ChineseRemainder",
    "cyclotomic",
    "factorset",
    "factorEQ",
    "FactorInteger",
    "fermat",
    "GIgcd",
    "igcdex",
    "ifactor",
    "ifactors",
    "integral_basis",
    "iperfpow",
    "iratrecon",
    "iscyclotomic",
    "isqrfree",
    "issqrfree",
    "imagunit",
    "kronecker",
    "mcombine",
    "migcdex",
    "minkowski",
    "nearestp",
    "nthconver",
    "nthdenom",
    "nthnumer",
    "nthpow",
    "pdexpand",
    "pprimroot",
    "pi",
    "quadres",
    "rootsunity",
    "safeprime",
    "sq2factor",
    "Sq2factor",
    "sum2sqr",
    "thue",
    "isprime",
    "issqr",
    "ithrational",
    "ithprime",
    "isqrt",
    "iroot",
    "nextprime",
    "prevprime",
    "igcd",
    "ilcm",
    "invphi",
    "index",
    "mlog",
    "mersenne",
    "phi",
    "Totient",
    "tau",
    "sigma",
    "SumOfDivisors",
    "mobius",
    "divisors",
    "Divisors",
    "legendre",
    "jacobi",
    "order",
    "primroot",
    "lambda",
    "msqrt",
    "mroot",
    "bernoulli",
    "euler",
    "fibonacci",
    "numbpart",
    "mipolys",
    "ContinuedFractions",
];

/// The commands exported by the `Statistics` package.
///
/// `Beta` is deliberately absent: the bare name is Maple's Beta function in
/// this calculator, so the distribution is only reachable through the
/// qualified form `Statistics[Beta](a, b)`.
const STATISTICS_COMMANDS: &[&str] = &[
    "RandomVariable",
    "Normal",
    "Uniform",
    "Binomial",
    "Poisson",
    "Exponential",
    "Gamma",
    "ChiSquare",
    "StudentT",
    "Bernoulli",
    "DiscreteUniform",
    "Geometric",
    "LogNormal",
    "Weibull",
    "PDF",
    "CDF",
    "Quantile",
    "Probability",
    "Mean",
    "Median",
    "Mode",
    "Variance",
    "StandardDeviation",
    "Skewness",
    "Kurtosis",
    "Covariance",
    "Correlation",
    "Describe",
    "Sample",
    "Regression",
    "LinearFit",
    "Fit",
    "OneTTest",
    "OneSampleTTest",
    "TwoTTest",
    "TwoSampleTTest",
    "OneSampleChiSquareTest",
    "OneWayANOVA",
    "HypothesisTests",
    "Statistics:-HypothesisTests",
    "TTest",
    "ZTest",
    "ChiSquareTest",
    "FTest",
    "ANOVA",
    "CorrelationTest",
    "GoodnessOfFit",
    "ConfidenceInterval",
    "Histogram",
    "ScatterPlot",
    "BoxPlot",
    "DataSeries",
];

/// The commands exported by the `plots` package.
const PLOTS_COMMANDS: &[&str] = &[
    "plot",
    "plot2d",
    "plot3d",
    "display",
    "animate",
    "animate3d",
    "pointplot",
    "pointplot3d",
    "polarplot",
    "parametricplot",
    "contourplot",
    "contourplot3d",
    "implicitplot",
    "implicitplot3d",
    "fieldplot",
    "fieldplot3d",
    "gradplot",
    "spacecurve",
    "tubeplot",
    "polygonplot",
    "polygonplot3d",
    "listplot",
    "listplot3d",
    "matrixplot",
    "densityplot",
    "logplot",
    "semilogplot",
    "loglogplot",
    "textplot",
    "textplot3d",
    "arrow",
    "inequal",
    "odeplot",
    "complexplot",
    "dualaxisplot",
    "setoptions",
    "setoptions3d",
];

/// The commands exported by the `plottools` package.
const PLOTTOOLS_COMMANDS: &[&str] = &[
    "line",
    "point",
    "circle",
    "rectangle",
    "polygon",
    "sphere",
    "cylinder",
    "cone",
    "cube",
];

/// The commands exported by the `Optimization` package.
const OPTIMIZATION_COMMANDS: &[&str] = &[
    "Minimize",
    "Maximize",
    "LPSolve",
    "LSSolve",
    "NLPSolve",
    "QPSolve",
    "Interactive",
];

/// All registered packages.
pub(crate) const PACKAGES: &[Package] = &[
    Package {
        name: "Magma",
        commands: &[
            "AreIsomorphic",
            "CayleyColorTable",
            "Center",
            "Centre",
            "Centralizer",
            "Centraliser",
            "Commutant",
            "CountIdempotents",
            "CountSquares",
            "Enumerate",
            "Format",
            "GetIsomorphism",
            "HasIdentity",
            "HasLeftIdentity",
            "HasLeftZero",
            "HasRightIdentity",
            "HasRightZero",
            "HasZero",
            "IdempotentElements",
            "Identity",
            "IsAlternative",
            "IsAntiCommutative",
            "IsAssociative",
            "IsBand",
            "IsCommutative",
            "IsCrossedSet",
            "IsDiassociative",
            "IsDistributive",
            "IsExtra",
            "IsFlexible",
            "IsGroup",
            "IsIdempotent",
            "IsIdentity",
            "IsJordan",
            "IsKei",
            "IsLeftAlternative",
            "IsLeftBol",
            "IsLeftDistributive",
            "IsLeftIdentity",
            "IsLeftInvertible",
            "IsLeftInvolutary",
            "IsLeftSemimedial",
            "IsLeftZero",
            "IsLoop",
            "IsMedial",
            "IsMonoid",
            "IsParamedial",
            "IsPower3Associative",
            "IsPowerAssociative",
            "IsQuandle",
            "IsQuasigroup",
            "IsQuasitrivial",
            "IsRack",
            "IsRightAlternative",
            "IsRightBol",
            "IsRightDistributive",
            "IsRightIdentity",
            "IsRightInvertible",
            "IsRightInvolutary",
            "IsRightSemimedial",
            "IsRightZero",
            "IsSemigroup",
            "IsSimple",
            "IsSquag",
            "IsSteiner",
            "IsSubMagma",
            "IsSzasz",
            "IsZero",
            "IsZeropotent",
            "IsomorphicCopy",
            "IsomorphismClasses",
            "IsomorphismClassRepresentatives",
            "LeftIdentity",
            "Nucleus",
            "RandomMagma",
            "Rank",
            "RightIdentity",
            "Squares",
            "SubMagmaCayleyTable",
            "SubMagmaClosure",
            "TransportStructure",
            "Unrank",
            "Zero",
        ],
        eval: magma::command,
    },
    Package {
        name: "NumberTheory",
        commands: NUMBER_THEORY_COMMANDS,
        eval: number_theory::command,
    },
    Package {
        name: "numtheory",
        commands: NUMBER_THEORY_COMMANDS,
        eval: number_theory::command,
    },
    Package {
        name: "combinat",
        commands: &[
            "fibonacci",
            "numbpart",
            "bernoulli",
            "euler",
            "mipolys",
            "choose",
            "permute",
        ],
        eval: number_theory::command,
    },
    Package {
        name: "algcurves",
        commands: &[
            "AbelMap",
            "algfun_series_sol",
            "differentials",
            "differential",
            "genus",
            "homogeneous",
            "homology",
            "implicitize",
            "integral_basis",
            "intersectcurves",
            "is_hyperelliptic",
            "j_invariant",
            "monodromy",
            "parametrization",
            "place",
            "divisor",
            "RiemannRoch",
            "periodmatrix",
            "plot_knot",
            "plot_real_curve",
            "puiseux",
            "Siegel",
            "singularities",
            "Weierstrassform",
        ],
        eval: algcurves::command,
    },
    Package {
        name: "powseries",
        commands: &["powpoly", "tpsform"],
        eval: powseries::command,
    },
    Package {
        name: "numapprox",
        commands: &["chebyshev", "pade", "minimax", "rational", "continued_fraction"],
        eval: crate::symbolic::numapprox::command,
    },
    Package {
        name: "CurveFitting",
        commands: &[
            "PolynomialInterpolation",
            "Interpolation",
            "Spline",
            "LeastSquares",
            "Fit",
        ],
        eval: crate::symbolic::curve_fitting::command,
    },
    Package {
        name: "RootFinding",
        commands: &[
            "Bisection",
            "Newton",
            "Secant",
            "NextZero",
            "AnalyticRoots",
            "PolynomialRoots",
            "IsolateRoot",
            "RootBounding",
            "RealRoots",
            "ComplexRoots",
            "Contour",
        ],
        eval: crate::symbolic::root_finding::command,
    },
    Package {
        name: "RegularChains",
        commands: &[
            "PolynomialRing",
            "Triangularize",
            "Equations",
            "Inequations",
            "MainVariable",
            "Initial",
            "MainDegree",
            "Rank",
            "Tail",
            "Separant",
            "NormalForm",
            "SparsePseudoRemainder",
        ],
        eval: crate::symbolic::regular_chains::command,
    },
    Package {
        name: "Groebner",
        commands: &[
            "Basis",
            "NormalForm",
            "Reduce",
            "InterReduce",
            "LeadingTerm",
            "LeadingCoefficient",
            "LeadingMonomial",
            "HilbertDimension",
            "HilbertPolynomial",
            "IsZeroDimensional",
            "IsRadical",
            "Radical",
            "EliminationIdeal",
            "TestOrder",
            "MonomialOrder",
        ],
        eval: crate::symbolic::groebner::command,
    },
    Package {
        name: "Statistics",
        commands: STATISTICS_COMMANDS,
        eval: crate::symbolic::statistics::command,
    },
    Package {
        name: "DataSets",
        commands: data_sets::COMMANDS,
        eval: data_sets::command,
    },
    Package {
        name: "Import",
        commands: data_import::COMMANDS,
        eval: data_import::command,
    },
    Package {
        name: "Export",
        commands: data_export::COMMANDS,
        eval: data_export::command,
    },
    Package {
        name: "plots",
        commands: PLOTS_COMMANDS,
        eval: crate::symbolic::plotcmd::command,
    },
    Package {
        name: "plottools",
        commands: PLOTTOOLS_COMMANDS,
        eval: crate::symbolic::plotcmd::command,
    },
    Package {
        name: "XMLTools",
        commands: xml_tools::COMMANDS,
        eval: xml_tools::command,
    },
    Package {
        name: "JSONTools",
        commands: json_tools::COMMANDS,
        eval: json_tools::command,
    },
    Package {
        name: "Optimization",
        commands: OPTIMIZATION_COMMANDS,
        eval: crate::symbolic::optimization::command,
    },
    Package {
        name: "IntegrationTools",
        commands: &[
            "GetIntegrand",
            "GetVariable",
            "GetVariables",
            "GetRange",
            "GetBounds",
            "GetOptions",
            "Flip",
            "Expand",
            "Combine",
            "Split",
            "Parts",
            "Change",
            "StripOptions",
        ],
        eval: integration_tools::command,
    },
    Package {
        name: "StringTools",
        commands: string_tools::COMMANDS,
        eval: string_tools::command,
    },
    Package {
        name: "Logic",
        commands: logic::COMMANDS,
        eval: logic::command,
    },
    Package {
        name: "DEtools",
        commands: detools::COMMANDS,
        eval: detools::command,
    },
    Package {
        name: "PDEtools",
        commands: pdetools::COMMANDS,
        eval: pdetools::command,
    },
    Package {
        name: "LinearAlgebra",
        commands: linear_algebra::COMMANDS,
        eval: linear_algebra::command,
    },
    Package {
        name: "inttrans",
        commands: inttrans::COMMANDS,
        eval: inttrans::command,
    },
    Package {
        name: "VectorCalculus",
        commands: vector_calculus::COMMANDS,
        eval: vector_calculus::command,
    },
    Package {
        name: "DifferentialGeometry",
        commands: differential_geometry::COMMANDS,
        eval: differential_geometry::command,
    },
    Package {
        name: "orthopoly",
        commands: orthopoly::COMMANDS,
        eval: orthopoly::command,
    },
    Package {
        name: "GraphTheory",
        commands: graph_theory::COMMANDS,
        eval: graph_theory::command,
    },
    Package {
        name: "Combinatorial",
        commands: combinatorial::COMMANDS,
        eval: combinatorial::command,
    },
    Package {
        name: "Geometry",
        commands: geometry::COMMANDS,
        eval: geometry::command,
    },
    Package {
        name: "LieAlgebras",
        commands: lie_algebras::COMMANDS,
        eval: lie_algebras::command,
    },
    Package {
        name: "conformal",
        commands: conformal::COMMANDS,
        eval: conformal::command,
    },
    Package {
        name: "NumericalAnalysis",
        commands: numerical_analysis::COMMANDS,
        eval: numerical_analysis::command,
    },
    Package {
        name: "GlobalOptimization",
        commands: global_optimization::COMMANDS,
        eval: global_optimization::command,
    },
    Package {
        name: "SignalProcessing",
        commands: signal_processing::COMMANDS,
        eval: signal_processing::command,
    },
    Package {
        name: "Units",
        commands: units::COMMANDS,
        eval: units::command,
    },
    Package {
        name: "Finance",
        commands: finance::COMMANDS,
        eval: finance::command,
    },
    Package {
        name: "LREtools",
        commands: lretools::COMMANDS,
        eval: lretools::command,
    },
    Package {
        name: "PolyhedralSets",
        commands: polyhedral_sets::COMMANDS,
        eval: polyhedral_sets::command,
    },
    Package {
        name: "Wavelets",
        commands: wavelets::COMMANDS,
        eval: wavelets::command,
    },
    Package {
        name: "DynamicSystems",
        commands: dynamic_systems::COMMANDS,
        eval: dynamic_systems::command,
    },
    Package {
        name: "RobustControl",
        commands: robust_control::COMMANDS,
        eval: robust_control::command,
    },
    Package {
        name: "ScientificConstants",
        commands: scientific_constants::COMMANDS,
        eval: scientific_constants::command,
    },
    Package {
        name: "AutomaticDifferentiation",
        commands: automatic_differentiation::COMMANDS,
        eval: automatic_differentiation::command,
    },
    Package {
        name: "Chemistry",
        commands: chemistry::COMMANDS,
        eval: chemistry::command,
    },
    Package {
        name: "DifferentialOperators",
        commands: differential_operators::COMMANDS,
        eval: differential_operators::command,
    },
    Package {
        name: "Interval",
        commands: interval::COMMANDS,
        eval: interval::command,
    },
    Package {
        name: "ParametricProblems",
        commands: parametric_problems::COMMANDS,
        eval: parametric_problems::command,
    },
    Package {
        name: "RationalNormalForms",
        commands: rational_normal_forms::COMMANDS,
        eval: rational_normal_forms::command,
    },
    Package {
        name: "SpatialGraphs",
        commands: spatial_graphs::COMMANDS,
        eval: spatial_graphs::command,
    },
    Package {
        name: "ThermophysicalData",
        commands: thermophysical_data::COMMANDS,
        eval: thermophysical_data::command,
    },
    Package {
        name: "Tolerances",
        commands: tolerances::COMMANDS,
        eval: tolerances::command,
    },
    Package {
        name: "LibraryTools",
        commands: library_tools::COMMANDS,
        eval: library_tools::command,
    },
    Package {
        name: "GroupTheory",
        commands: group_theory::COMMANDS,
        eval: group_theory::command,
    },
    Package {
        name: "Grassmann",
        commands: grassmann::COMMANDS,
        eval: grassmann::command,
    },
    Package {
        name: "Fractals",
        commands: fractals::COMMANDS,
        eval: fractals::command,
    },    Package {
        name: "ImageTools",
        commands: image_tools::COMMANDS,
        eval: image_tools::command,
    },
    Package {
        name: "AudioTools",
        commands: audio_tools::COMMANDS,
        eval: audio_tools::command,
    },
    Package {
        name: "Parallel",
        commands: parallel_tools::PARALLEL_COMMANDS,
        eval: parallel_tools::command,
    },
    Package {
        name: "Grid",
        commands: parallel_tools::GRID_COMMANDS,
        eval: parallel_tools::command,
    },
    Package {
        name: "TestSuite",
        commands: test_suite::COMMANDS,
        eval: test_suite::command,
    },
    Package {
        name: "VariationalCalculus",
        commands: variational_calculus::COMMANDS,
        eval: variational_calculus::command,
    },
    Package {
        name: "Asymptotics",
        commands: asymptotics::COMMANDS,
        eval: asymptotics::command,
    },
    Package {
        name: "TimeSeries",
        commands: time_series::COMMANDS,
        eval: time_series::command,
    },
    Package {
        name: "BooleanNetworks",
        commands: boolean_networks::COMMANDS,
        eval: boolean_networks::command,
    },
    Package {
        name: "HopfAlgebras",
        commands: hopf_algebras::COMMANDS,
        eval: hopf_algebras::command,
    },
    Package {
        name: "Scheduling",
        commands: scheduling::COMMANDS,
        eval: scheduling::command,
    },
    Package {
        name: "BEM",
        commands: bem::COMMANDS,
        eval: bem::command,
    },
    Package {
        name: "TDA",
        commands: tda::COMMANDS,
        eval: tda::command,
    },
    Package {
        name: "OrthogonalPolynomials",
        commands: orthogonal_polynomials::COMMANDS,
        eval: orthogonal_polynomials::command,
    },
    Package {
        name: "IntegerRelations",
        commands: integer_relations::COMMANDS,
        eval: integer_relations::command,
    },
    Package {
        name: "KnotTheory",
        commands: knot_theory::COMMANDS,
        eval: knot_theory::command,
    },
    Package {
        name: "p-adic",
        commands: padic::COMMANDS,
        eval: padic::command,
    },
    Package {
        name: "padic",
        commands: padic::COMMANDS,
        eval: padic::command,
    },
    Package {
        name: "ListTools",
        commands: list_tools::COMMANDS,
        eval: list_tools::command,
    },
];

/// True when `name` is a package name or one of its commands.
///
/// Used by [`crate::symbolic::pipeline`] to keep package calls unevaluated
/// during numeric collapse, and by
/// [`crate::symbolic::calculus`] to know when to dispatch here.
#[must_use]
pub fn handles(name: &str) -> bool {
    PACKAGES
        .iter()
        .any(|p| p.name == name || p.commands.contains(&name))
}

/// Dispatch `name`/`children` to the package that owns it.
///
/// Returns `None` when no package owns `name`; the caller then falls back to
/// ordinary handling.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    // Package-qualified form: `Package[Command](args)` →
    //   Call("Package", [Var(Command), args...])
    if let Some(pkg) = PACKAGES.iter().find(|p| p.name == name) {
        // A command name that is also a named constant (for example
        // `NumberTheory[phi]`) arrives as `Const` after symbol resolution, so
        // both `Var` and `Const` can occupy the command position.
        let (cmd, args): (&str, &[Term]) = match children.split_first() {
            Some((Term::Var(cmd), args)) => (cmd.as_str(), args),
            Some((Term::Const(cmd), args)) => (*cmd, args),
            _ => return None,
        };
        return (pkg.eval)(cmd, args);
    }
    // Unqualified form: `Command(args)`.  A name may be owned by more than one
    // package (for example `Split` exists in both IntegrationTools and
    // StringTools); try owners in order and accept the first concrete result.
    for pkg in PACKAGES {
        if pkg.commands.contains(&name) {
            if let Some(term) = (pkg.eval)(name, children) {
                return Some(term);
            }
        }
    }
    None
}
