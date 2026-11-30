//! tex2typst's predefined-macro pass (`tex-semantic-analysis.ts`).

use super::parser::parse_tex;
use super::tex::{TexNode, TexTokenType};

const PREDEFINED_MACROS: &[(&str, &str)] = &[
    ("\\varGamma", "\\mathit{\\Gamma}"),
    ("\\varDelta", "\\mathit{\\Delta}"),
    ("\\varTheta", "\\mathit{\\Theta}"),
    ("\\varLambda", "\\mathit{\\Lambda}"),
    ("\\varXi", "\\mathit{\\Xi}"),
    ("\\varPi", "\\mathit{\\Pi}"),
    ("\\varSigma", "\\mathit{\\Sigma}"),
    ("\\varUpsilon", "\\mathit{\\Upsilon}"),
    ("\\varPhi", "\\mathit{\\Phi}"),
    ("\\varPsi", "\\mathit{\\Psi}"),
    ("\\varOmega", "\\mathit{\\Omega}"),
    ("\\doteq", "\\dot{=}"),
];

/// `expand_tex_predefined_macros`: `\varGamma`, `\doteq` and the like, rewritten bottom-up (not inside a `\sqrt`'s
/// `[n]`, which the JavaScript's traversal skips).
pub(super) fn expand_predefined_macros(node: TexNode) -> Option<TexNode> {
    let all = |nodes: Vec<TexNode>| {
        nodes
            .into_iter()
            .map(expand_predefined_macros)
            .collect::<Option<Vec<_>>>()
    };
    let boxed = |node: Box<TexNode>| expand_predefined_macros(*node).map(Box::new);
    Some(match node {
        TexNode::Terminal(head) => {
            match PREDEFINED_MACROS
                .iter()
                .find(|(name, _)| head.ty == TexTokenType::Command && head.value == *name)
            {
                Some((_, target)) => parse_tex(target)?,
                None => TexNode::Terminal(head),
            }
        }
        TexNode::Text(_) => node,
        TexNode::Group(items) => TexNode::Group(all(items)?),
        TexNode::SupSub { base, sup, sub } => TexNode::SupSub {
            base: boxed(base)?,
            sup: match sup {
                Some(n) => Some(boxed(n)?),
                None => None,
            },
            sub: match sub {
                Some(n) => Some(boxed(n)?),
                None => None,
            },
        },
        TexNode::FuncCall { head, args, data } => TexNode::FuncCall {
            head,
            args: all(args)?,
            data,
        },
        TexNode::LeftRight { body, left, right } => TexNode::LeftRight {
            body: boxed(body)?,
            left,
            right,
        },
        TexNode::BeginEnd { head, matrix, data } => TexNode::BeginEnd {
            head,
            matrix: matrix.into_iter().map(all).collect::<Option<_>>()?,
            data: match data {
                Some(n) => Some(boxed(n)?),
                None => None,
            },
        },
    })
}
