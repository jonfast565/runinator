import unittest
from runinator_sdk.native_source import infer

class NativeSourceTests(unittest.TestCase):
    def check(self,family,filename,source,handler='greet'):
        declarations=infer({filename:source},{'exports':[{'name':'greet','handler':handler}]},family)
        self.assertEqual(len(declarations),1)
        self.assertEqual(declarations[0]['input'][0]['name'],'name')
        self.assertEqual(declarations[0]['input'][0]['type'],{'type':'string'})
        self.assertEqual(declarations[0]['output'][0]['name'],'message')
        return declarations[0]

    def test_go_native_records_json_names_and_context(self):
        self.check('go','main.go','''package main
 type Input struct { Name string `json:"name"` }
 type Output struct { Message string `json:"message"` }
 func Greet(input Input, context *runinator.Context) (Output, error) { panic("must not execute") }
 ''','Greet')

    def test_typescript_records_optional_nested_alias_and_async(self):
        declaration=self.check('node','actions.ts','''
 interface Input {name: string; count?: number; tags: Array<string>; settings: Settings;}
 type Settings = {enabled: boolean;};
 interface Output {message: string;}
 export async function greet(input: Input, context: Context): Promise<Output> { throw new Error("must not execute"); }
 ''','actions.greet')
        self.assertFalse(declaration['input'][1]['required'])
        self.assertEqual(declaration['input'][2]['type']['type'],'array')
        self.assertEqual(declaration['input'][3]['type']['type'],'struct')

    def test_csharp_positional_records_and_task(self):
        self.check('csharp','Actions.cs','''
 public record Input(string Name);
 public record Output(string Message);
 public static Task<Output> Greet(Input input, Context context) { throw new Exception(); }
 ''','Greet')

    def test_swift_codable_records(self):
        self.check('swift','Actions.swift','''
 struct Input: Codable { let name: String }
 struct Output: Codable { let message: String }
 func greet(input: Input, context: Context) throws -> Output { fatalError() }
 ''')

    def test_unknown_native_type_requires_explicit_contract(self):
        with self.assertRaisesRegex(ValueError,'unresolved native type'):
            infer({'a.ts':'export function greet(input: Custom): string { throw 1; }'},
                  {'exports':[{'name':'greet','handler':'greet'}]},'node')

    def test_comments_and_strings_are_not_functions(self):
        self.assertEqual(infer({'a.ts':'// function greet(input: Custom): string {\nconst text = "function greet()";'},
                              {'exports':[{'name':'greet','handler':'greet'}]},'node'),[])
